//! chain-lsp as an editor starts it: its own process, LSP over standard
//! input and output, and the schema of a host from a file. No host runs.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

struct Editor {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Editor {
    fn send(&mut self, message: &Value) {
        let body = message.to_string();
        write!(self.input, "Content-Length: {}\r\n\r\n{body}", body.len()).expect("the server reads");
        self.input.flush().expect("the server reads");
    }

    fn receive(&mut self) -> Value {
        let mut length = 0;
        loop {
            let mut line = String::new();
            self.output.read_line(&mut line).expect("the server writes");
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            if let Some(n) = line.strip_prefix("Content-Length: ") {
                length = n.parse().expect("a length");
            }
        }
        let mut body = vec![0; length];
        self.output.read_exact(&mut body).expect("the server writes");
        serde_json::from_slice(&body).expect("JSON")
    }

    /// The next message with `key` equal to `value`.
    fn until(&mut self, key: &str, value: &Value) -> Value {
        loop {
            let message = self.receive();
            if &message[key] == value {
                return message;
            }
        }
    }
}

#[test]
fn an_editor_gets_the_lints_and_their_fixes_over_stdio() {
    let dir = tempfile::tempdir().unwrap();
    let schema = dir.path().join("schema.json");
    std::fs::write(&schema, include_str!("fixtures/schema.json")).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_chain-lsp"))
        .arg("--schema")
        .arg(&schema)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("chain-lsp starts");
    let (input, output) = (child.stdin.take().unwrap(), BufReader::new(child.stdout.take().unwrap()));
    let mut editor = Editor { child, input, output };

    editor.send(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "capabilities": {} } }));
    let initialized = editor.until("id", &json!(1));
    assert_eq!(initialized["result"]["capabilities"]["codeActionProvider"], true);
    editor.send(&json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }));

    let uri = "file:///project/glue.chain";
    let document = json!({ "uri": uri, "languageId": "chain", "version": 1, "text": "chain 1\nsaturation drive=6dB\n" });
    editor.send(&json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": { "textDocument": document } }));
    let published = editor.until("method", &json!("textDocument/publishDiagnostics"));
    assert_eq!(published["params"]["diagnostics"][0]["code"], "L004", "{published}");

    let range = published["params"]["diagnostics"][0]["range"].clone();
    let params = json!({ "textDocument": { "uri": uri }, "range": range, "context": { "diagnostics": [] } });
    editor.send(&json!({ "jsonrpc": "2.0", "id": 2, "method": "textDocument/codeAction", "params": params }));
    let actions = editor.until("id", &json!(2));
    assert_eq!(actions["result"][0]["title"], "Remove the field (L004)", "{actions}");

    editor.send(&json!({ "jsonrpc": "2.0", "id": 3, "method": "shutdown" }));
    editor.until("id", &json!(3));
    editor.send(&json!({ "jsonrpc": "2.0", "method": "exit" }));
    assert!(editor.child.wait().unwrap().success(), "chain-lsp ends after exit");
}
