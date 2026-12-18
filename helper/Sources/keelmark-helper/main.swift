import Foundation

// Protocol: one JSON object per line on stdin, one JSON reply per line on stdout.
//   {"id": 1, "method": "version"}            -> {"id": 1, "result": {"version": "0.0.0"}}
//   {"id": 2, "method": "ocr", "params": ...} -> not implemented yet
// A line that isn't a valid request gets {"error": "..."} with no id, so the caller never hangs.
// Methods planned (HelperClient in packages/core/src/contracts.ts): ocr (Vision),
// classifyClaim (Foundation Models, macOS 26), keychainGet, keychainSet, entitlements.

struct Request: Decodable {
    let id: Int
    let method: String
}

struct Reply: Encodable {
    let id: Int?
    let result: [String: String]?
    let error: String?
}

let version = "0.0.0"

func send(_ reply: Reply) {
    if let out = try? JSONEncoder().encode(reply), let text = String(data: out, encoding: .utf8) {
        print(text)
        fflush(stdout)
    }
}

while let line = readLine() {
    let reply: Reply
    guard let data = line.data(using: .utf8),
          let request = try? JSONDecoder().decode(Request.self, from: data)
    else {
        send(Reply(id: nil, result: nil, error: "invalid request: expected {\"id\": number, \"method\": string}"))
        continue
    }
    switch request.method {
    case "version":
        reply = Reply(id: request.id, result: ["version": version], error: nil)
    default:
        reply = Reply(id: request.id, result: nil, error: "not implemented: \(request.method)")
    }
    send(reply)
}
