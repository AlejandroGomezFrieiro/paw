//! chain-lsp as an editor starts it: its own process, LSP over standard
//! input and output, and the schema of a host or the folders of the
//! definitions of linked splits on its command line. No host runs.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

struct Editor {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    /// The answer to `initialize`.
    initialized: Value,
}

impl Editor {
    /// chain-lsp with the arguments `args`, initialized.
    fn start(args: &[&std::ffi::OsStr]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_chain-lsp"))
            .args(args)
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
    fn stop(mut self, id: i32) {
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": "shutdown" }));
        self.until("id", &json!(id));
        self.send(&json!({ "jsonrpc": "2.0", "method": "exit" }));
        assert!(self.child.wait().expect("an exit").success(), "chain-lsp ends after exit");
    }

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
    let mut editor = Editor::start(&["--schema".as_ref(), schema.as_os_str()]);
    assert_eq!(editor.initialized["result"]["capabilities"]["codeActionProvider"], true);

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
    editor.stop(3);
}

#[test]
fn an_editor_goes_from_a_link_to_its_definition_in_the_project_or_in_a_store_layer() {
    let dir = tempfile::tempdir().unwrap();
    let song = dir.path().join("My song");
    let user = dir.path().join("user/templates/rack");
    std::fs::create_dir_all(song.join("templates/rack")).unwrap();
    std::fs::create_dir_all(song.join("parts/Bass")).unwrap();
    std::fs::create_dir_all(&user).unwrap();
    for (folder, name) in [(&song.join("templates/rack"), "Glue"), (&user, "Glue"), (&user, "Bus glue")] {
        std::fs::write(folder.join(format!("{name}.chain")), format!("chain 1 \"{name}\"\ncompressor\n")).unwrap();
    }
    let mut editor = Editor::start(&["--link-folder".as_ref(), "templates/rack".as_ref(), "--link-folder".as_ref(), user.as_os_str()]);

    let uri = "file://".to_owned() + &song.join("parts/Bass/devices.chain").to_string_lossy().replace(' ', "%20");
    let text = "chain 2\nstrip #1\n  rack #2 link \"Glue\"\n    eq #3\n  rack #4 link \"Bus glue\"\n    eq #5\n  rack #6 link \"Lost\"\n    eq #7\n";
    let document = json!({ "uri": uri, "languageId": "chain", "version": 1, "text": text });
    editor.send(&json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": { "textDocument": document } }));
    let mut definition = |id: i32, line: u32, character: u32| {
        let params = json!({ "textDocument": { "uri": uri }, "position": { "line": line, "character": character } });
        editor.send(&json!({ "jsonrpc": "2.0", "id": id, "method": "textDocument/definition", "params": params }));
        editor.until("id", &json!(id))["result"].clone()
    };
    let file = |path: std::path::PathBuf| "file://".to_owned() + &path.to_string_lossy().replace(' ', "%20");
    assert_eq!(
        definition(2, 2, 11)["uri"],
        file(song.join("templates/rack/Glue.chain")),
        "from `link`, the template of the project, which is nearer than the one of the user"
    );
    assert_eq!(definition(3, 4, 19)["uri"], file(user.join("Bus glue.chain")), "from the name, the template of the user");
    assert_eq!(definition(4, 6, 19), Value::Null, "a definition that no folder has");
    editor.stop(5);
}
