export * from './model.js';
export * from './contracts.js';
export * from './platforms.js';
export * from './rules.js';
export * from './engine.js';

declare const __KEELMARK_VERSION__: string | undefined;

/** Set at release time by `bun build --define __KEELMARK_VERSION__='"1.2.3"'`; 0.0.0 in dev. */
export const VERSION: string =
  typeof __KEELMARK_VERSION__ === 'string' ? __KEELMARK_VERSION__ : '0.0.0';
export * from './demo.js';
export * from './project/adapter.js';
export { detectStack, type DetectedStack } from './project/detect.js';
export { type Introspect, readExpo } from './project/expo.js';
export { readIosNative, parseStrings } from './project/ios.js';
export { readAndroidNative, parseManifest } from './project/android.js';
export * from './builds/adapter.js';
export { type BuildRead, parsePlistLike, readAab, readIpa } from './builds/readers.js';
export { decodeXmlNode } from './builds/proto.js';
