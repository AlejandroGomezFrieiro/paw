//! chain-lsp as an editor starts it: its own process, LSP over standard
//! input and output.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

pub(crate) struct Editor {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    /// The answer to `initialize`.
    pub(crate) initialized: Value,
}

impl Editor {
    /// chain-lsp as `command` starts it, initialized.
    pub(crate) fn start(mut command: Command) -> Self {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("chain-lsp starts");
        let (input, output) = (child.stdin.take().expect("a pipe in"), BufReader::new(child.stdout.take().expect("a pipe out")));
        let mut editor = Editor { child, input, output, initialized: Value::Null };
        editor.send(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "capabilities": {} } }));
        editor.initialized = editor.until("id", &json!(1));
        editor.send(&json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }));
        editor
    }

    /// Shut the server down as an editor does, and check that it ends.
    pub(crate) fn stop(mut self, id: i32) {
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": "shutdown" }));
        self.until("id", &json!(id));
        self.send(&json!({ "jsonrpc": "2.0", "method": "exit" }));
        assert!(self.child.wait().expect("an exit").success(), "chain-lsp ends after exit");
    }

    pub(crate) fn send(&mut self, message: &Value) {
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
    pub(crate) fn until(&mut self, key: &str, value: &Value) -> Value {
        loop {
            let message = self.receive();
            if &message[key] == value {
                return message;
            }
        }
    }
}
