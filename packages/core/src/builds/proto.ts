/**
 * Just enough protobuf to read the AndroidManifest.xml inside an .aab, which aapt2 stores as an
 * `aapt.pb.XmlNode` (frameworks/base/tools/aapt2/Resources.proto), not as text XML.
 */

export interface XmlElement {
  name: string;
  namespaceUri: string;
  attributes: Array<{ namespaceUri: string; name: string; value: string }>;
  children: XmlElement[];
}

interface Field {
  no: number;
  wire: number;
  /** Varint value (wire 0) or bytes (wire 2). */
  int?: number;
  bytes?: Uint8Array;
}

function* fields(buf: Uint8Array): Generator<Field> {
  let i = 0;
  const varint = (): number => {
    let result = 0;
    let shift = 0;
    for (;;) {
      if (i >= buf.length) throw new Error('truncated protobuf');
      const byte = buf[i++] as number;
      result += (byte & 0x7f) * 2 ** shift;
      if (byte < 0x80) return result;
      shift += 7;
    }
  };
  while (i < buf.length) {
    const key = varint();
    const no = Math.floor(key / 8);
    const wire = key & 7;
    if (wire === 0) yield { no, wire, int: varint() };
    else if (wire === 2) {
      const len = varint();
      if (i + len > buf.length) throw new Error('truncated protobuf');
      yield { no, wire, bytes: buf.subarray(i, i + len) };
      i += len;
    } else if (wire === 1) i += 8;
    else if (wire === 5) i += 4;
    else throw new Error(`unsupported protobuf wire type ${wire}`);
  }
}

const text = new TextDecoder();

/** Decode an XmlNode; returns its element, or null for a text node. */
export function decodeXmlNode(buf: Uint8Array): XmlElement | null {
  for (const f of fields(buf)) {
    if (f.no === 1 && f.bytes) return decodeElement(f.bytes);
  }
  return null;
}

function decodeElement(buf: Uint8Array): XmlElement {
  const el: XmlElement = { name: '', namespaceUri: '', attributes: [], children: [] };
  for (const f of fields(buf)) {
    if (!f.bytes) continue;
    if (f.no === 2) el.namespaceUri = text.decode(f.bytes);
    else if (f.no === 3) el.name = text.decode(f.bytes);
    else if (f.no === 4) el.attributes.push(decodeAttribute(f.bytes));
    else if (f.no === 5) {
      const child = decodeXmlNode(f.bytes);
      if (child) el.children.push(child);
    }
  }
  return el;
}

function decodeAttribute(buf: Uint8Array): XmlElement['attributes'][number] {
  const attr = { namespaceUri: '', name: '', value: '' };
  let compiled: string | undefined;
  for (const f of fields(buf)) {
    if (!f.bytes) continue;
    if (f.no === 1) attr.namespaceUri = text.decode(f.bytes);
    else if (f.no === 2) attr.name = text.decode(f.bytes);
    else if (f.no === 3) attr.value = text.decode(f.bytes);
    else if (f.no === 6) compiled = compiledValue(f.bytes);
  }
  // Numbers like versionCode may only be stored compiled (Item.prim.int_decimal_value).
  if (!attr.value && compiled !== undefined) attr.value = compiled;
  return attr;
}

/** Item { str = 2 { value = 1 }, prim = 7 { int_decimal_value = 6 } } */
function compiledValue(buf: Uint8Array): string | undefined {
  for (const f of fields(buf)) {
    if (f.no === 2 && f.bytes) {
      for (const s of fields(f.bytes)) if (s.no === 1 && s.bytes) return text.decode(s.bytes);
    }
    if (f.no === 7 && f.bytes) {
      for (const p of fields(f.bytes)) if (p.no === 6 && p.int !== undefined) return String(p.int);
    }
  }
  return undefined;
}
