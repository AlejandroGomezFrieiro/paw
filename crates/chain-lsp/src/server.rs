//! The messages of the server: each request is a function of the open texts
//! and the host, and each change of a text publishes its diagnostics.

use std::collections::HashMap;

use chain_syntax::{
    CompletionKind, Severity, lint_text, complete, definition, format, format_with, hover, linked_definition,
    parse,
};
use lsp_server::{ErrorCode, Notification, Request, Response};
use lsp_types::notification::{
    DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument, Notification as _,
    PublishDiagnostics,
};
use lsp_types::request::{CodeActionRequest, Completion, Formatting, GotoDefinition, HoverRequest, Request as _};
use lsp_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams, CompletionItem, CompletionItemKind, CompletionParams, CompletionResponse, CompletionTextEdit,
    Diagnostic, DiagnosticSeverity, DidChangeTextDocumentParams, DidCloseTextDocumentParams,
    DidOpenTextDocumentParams, DocumentFormattingParams, GotoDefinitionParams,
    GotoDefinitionResponse, Hover, HoverContents, HoverParams, Location, MarkupContent, MarkupKind,
    NumberOrString, PublishDiagnosticsParams, TextDocumentPositionParams, TextEdit, Uri,
    WorkspaceEdit,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::host::Host;
use crate::links::uri_of;
use crate::position::{offset, range};

/// The notification of a client that changes [`Host::context`].
pub const CONTEXT: &str = "chain/context";

/// The open texts, by their URI, and the host.
pub(crate) struct Server {
    pub host: Host,
    texts: HashMap<String, String>,
}

impl Server {
    pub(crate) fn new(host: Host) -> Self {
        Self {
            host,
            texts: HashMap::new(),
        }
    }

    /// The answer to a request.
    pub(crate) fn request(&self, request: Request) -> Response {
        let id = request.id.clone();
        let result = match request.method.as_str() {
            Formatting::METHOD => answer(request, |params: DocumentFormattingParams| {
                self.format(&params)
            }),
            Completion::METHOD => answer(request, |params: CompletionParams| {
                self.complete(&params.text_document_position)
            }),
            HoverRequest::METHOD => answer(request, |params: HoverParams| {
                self.hover(&params.text_document_position_params)
            }),
            GotoDefinition::METHOD => answer(request, |params: GotoDefinitionParams| {
                self.definition(&params.text_document_position_params)
            }),
            CodeActionRequest::METHOD => answer(request, |params: CodeActionParams| {
                self.code_actions(&params)
            }),
            method => Err((
                ErrorCode::MethodNotFound,
                format!("chain-lsp does not answer `{method}`"),
            )),
        };
        match result {
            Ok(value) => Response::new_ok(id, value),
            Err((code, message)) => Response::new_err(id, code as i32, message),
        }
    }

    /// What the server sends after a notification: the diagnostics of a
    /// text that opened, changed or closed.
    pub(crate) fn notify(&mut self, notification: Notification) -> Vec<Notification> {
        let Notification { method, params } = notification;
        match method.as_str() {
            DidOpenTextDocument::METHOD => {
                let Ok(params) = serde_json::from_value::<DidOpenTextDocumentParams>(params) else {
                    return Vec::new();
                };
                let document = params.text_document;
                self.texts
                    .insert(document.uri.as_str().to_string(), document.text);
                vec![self.diagnostics(document.uri, Some(document.version))]
            }
            DidChangeTextDocument::METHOD => {
                let Ok(params) = serde_json::from_value::<DidChangeTextDocumentParams>(params)
                else {
                    return Vec::new();
                };
                // The server asks for the whole text at each change, so the
                // last change holds it.
                let Some(change) = params.content_changes.into_iter().last() else {
                    return Vec::new();
                };
                let document = params.text_document;
                self.texts
                    .insert(document.uri.as_str().to_string(), change.text);
                vec![self.diagnostics(document.uri, Some(document.version))]
            }
            DidCloseTextDocument::METHOD => {
                let Ok(params) = serde_json::from_value::<DidCloseTextDocumentParams>(params)
                else {
                    return Vec::new();
                };
                let uri = params.text_document.uri;
                self.texts.remove(uri.as_str());
                // An editor shows no diagnostics of a closed text.
                vec![publish(uri, Vec::new(), None)]
            }
            CONTEXT => {
                self.host.take_context(params);
                let mut uris: Vec<&String> = self.texts.keys().collect();
                uris.sort();
                uris.into_iter()
                    .filter_map(|uri| uri.parse::<Uri>().ok())
                    .map(|uri| self.diagnostics(uri, None))
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    fn text(&self, uri: &Uri) -> Result<&str, (ErrorCode, String)> {
        self.texts
            .get(uri.as_str())
            .map(String::as_str)
            .ok_or_else(|| {
                (
                    ErrorCode::InvalidParams,
                    format!("{} is not open", uri.as_str()),
                )
            })
    }

    /// The diagnostics of the language for a text: those of the parser
    /// and, with a schema, those of the check and the lints.
    fn found(&self, uri: &str, text: &str) -> Vec<chain_syntax::Diagnostic> {
        match &self.host.schema {
            Some(schema) => lint_text(text, schema, self.host.context_of(uri)),
            None => parse(text),
        }
        .diagnostics
    }

    /// The diagnostics of a text, as the editor shows them.
    fn diagnostics(&self, uri: Uri, version: Option<i32>) -> Notification {
        let text = self.texts.get(uri.as_str()).map_or("", String::as_str);
        let list = self.found(uri.as_str(), text).iter().map(|diagnostic| shown(text, diagnostic)).collect();
        publish(uri, list, version)
    }

    /// The fixes of the lints whose place meets the range of the request,
    /// each as a quick fix that edits the text.
    fn code_actions(
        &self,
        params: &CodeActionParams,
    ) -> Result<Option<Vec<CodeActionOrCommand>>, (ErrorCode, String)> {
        let uri = &params.text_document.uri;
        let text = self.text(uri)?;
        let (from, to) = (offset(text, params.range.start), offset(text, params.range.end));
        let actions = self
            .found(uri.as_str(), text)
            .iter()
            .filter(|diagnostic| diagnostic.span.start <= to && from <= diagnostic.span.end)
            .filter_map(|diagnostic| {
                let fix = diagnostic.fix.as_ref()?;
                let edits = fix
                    .edits
                    .iter()
                    .map(|edit| TextEdit { range: range(text, edit.start, edit.end), new_text: edit.text.clone() })
                    .collect();
                Some(CodeActionOrCommand::CodeAction(CodeAction {
                    title: format!("{} ({})", fix.title, diagnostic.code.as_str()),
                    kind: Some(CodeActionKind::QUICKFIX),
                    diagnostics: Some(vec![shown(text, diagnostic)]),
                    edit: Some(WorkspaceEdit { changes: Some(HashMap::from([(uri.clone(), edits)])), ..WorkspaceEdit::default() }),
                    is_preferred: Some(true),
                    ..CodeAction::default()
                }))
            })
            .collect();
        Ok(Some(actions))
    }

    /// The whole text in its one layout, as one edit. Null for a text with
    /// an error: the formatter changes no text that it cannot read.
    fn format(
        &self,
        params: &DocumentFormattingParams,
    ) -> Result<Option<Vec<TextEdit>>, (ErrorCode, String)> {
        let text = self.text(&params.text_document.uri)?;
        let formatted = match &self.host.schema {
            Some(schema) => format_with(text, schema),
            None => format(text),
        };
        Ok(formatted.ok().map(|new_text| {
            vec![TextEdit {
                range: range(text, 0, text.len()),
                new_text,
            }]
        }))
    }

    fn complete(
        &self,
        at: &TextDocumentPositionParams,
    ) -> Result<Option<CompletionResponse>, (ErrorCode, String)> {
        let text = self.text(&at.text_document.uri)?;
        let Some(schema) = &self.host.schema else {
            return Ok(None);
        };
        let context = self.host.context_of(at.text_document.uri.as_str());
        let items = complete(text, offset(text, at.position), schema, context)
            .into_iter()
            .map(|completion| CompletionItem {
                kind: Some(match completion.kind {
                    CompletionKind::Device => CompletionItemKind::CLASS,
                    CompletionKind::Split => CompletionItemKind::MODULE,
                    CompletionKind::Modulator => CompletionItemKind::EVENT,
                    CompletionKind::Node => CompletionItemKind::STRUCT,
                    CompletionKind::Parameter => CompletionItemKind::PROPERTY,
                    CompletionKind::Value => CompletionItemKind::ENUM_MEMBER,
                    CompletionKind::Lane | CompletionKind::Outside => CompletionItemKind::REFERENCE,
                }),
                detail: Some(completion.detail),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                    range: range(text, completion.span.start, completion.span.end),
                    new_text: completion.insert,
                })),
                label: completion.label,
                ..CompletionItem::default()
            })
            .collect();
        Ok(Some(CompletionResponse::Array(items)))
    }

    fn hover(&self, at: &TextDocumentPositionParams) -> Result<Option<Hover>, (ErrorCode, String)> {
        let text = self.text(&at.text_document.uri)?;
        let Some(schema) = &self.host.schema else {
            return Ok(None);
        };
        Ok(
            hover(text, offset(text, at.position), schema).map(|found| Hover {
                // A Markdown line break after each line.
                contents: HoverContents::Markup(MarkupContent {
                    kind: MarkupKind::Markdown,
                    value: found.lines.join("  \n"),
                }),
                range: Some(range(text, found.span.start, found.span.end)),
            }),
        )
    }

    fn definition(
        &self,
        at: &TextDocumentPositionParams,
    ) -> Result<Option<GotoDefinitionResponse>, (ErrorCode, String)> {
        let text = self.text(&at.text_document.uri)?;
        let place = offset(text, at.position);
        if let Some(name) = linked_definition(text, place) {
            let found = self.host.links.find(at.text_document.uri.as_str(), &name);
            return Ok(found.and_then(|path| uri_of(&path).parse::<Uri>().ok()).map(|uri| {
                GotoDefinitionResponse::Scalar(Location { uri, range: lsp_types::Range::default() })
            }));
        }
        Ok(definition(text, place).map(|span| {
            let location = Location {
                uri: at.text_document.uri.clone(),
                range: range(text, span.start, span.end),
            };
            GotoDefinitionResponse::Scalar(location)
        }))
    }
}

/// A diagnostic of the language as the editor shows it.
fn shown(text: &str, diagnostic: &chain_syntax::Diagnostic) -> Diagnostic {
    Diagnostic {
        range: range(text, diagnostic.span.start, diagnostic.span.end),
        severity: Some(match diagnostic.severity() {
            Severity::Error => DiagnosticSeverity::ERROR,
            Severity::Warning => DiagnosticSeverity::WARNING,
            Severity::Hint => DiagnosticSeverity::HINT,
        }),
        code: Some(NumberOrString::String(diagnostic.code.as_str().into())),
        source: Some("chain".into()),
        message: diagnostic.message.clone(),
        ..Diagnostic::default()
    }
}

/// The result of a handler as JSON, or an error for params that do not read.
fn answer<P: DeserializeOwned, R: Serialize>(
    request: Request,
    handler: impl FnOnce(P) -> Result<R, (ErrorCode, String)>,
) -> Result<Value, (ErrorCode, String)> {
    let params = serde_json::from_value(request.params)
        .map_err(|error| (ErrorCode::InvalidParams, error.to_string()))?;
    let result = handler(params)?;
    serde_json::to_value(result).map_err(|error| (ErrorCode::InternalError, error.to_string()))
}

fn publish(uri: Uri, diagnostics: Vec<Diagnostic>, version: Option<i32>) -> Notification {
    Notification::new(
        PublishDiagnostics::METHOD.into(),
        PublishDiagnosticsParams {
            uri,
            diagnostics,
            version,
        },
    )
}
