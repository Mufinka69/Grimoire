import { useLayoutEffect, useRef } from "react";
import { EditorState } from "@codemirror/state";
import { EditorView, keymap, lineNumbers } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";

interface SourceEditorProps {
  source: string;
  locked: boolean;
  onEdit(source: string): void;
  targetLine?: { line: number };
}

export function SourceEditor({ source, locked, onEdit, targetLine }: SourceEditorProps) {
  const host = useRef<HTMLDivElement>(null);
  const editor = useRef<EditorView | null>(null);
  const initialSource = useRef(source);
  const callbacks = useRef({ onEdit, locked });
  useLayoutEffect(() => {
    callbacks.current = { onEdit, locked };
  }, [onEdit, locked]);

  useLayoutEffect(() => {
    if (!host.current) return;
    const view = new EditorView({
      parent: host.current,
      state: EditorState.create({
        doc: initialSource.current,
        extensions: [
          EditorState.lineSeparator.of("\n"),
          lineNumbers(),
          history(),
          keymap.of([...defaultKeymap, ...historyKeymap]),
          EditorView.lineWrapping,
          EditorView.contentAttributes.of({ "aria-label": "Źródło LaTeX", spellcheck: "false" }),
          EditorState.changeFilter.of(() => !callbacks.current.locked),
          EditorView.updateListener.of((update) => {
            if (update.docChanged) callbacks.current.onEdit(update.state.sliceDoc());
          }),
        ],
      }),
    });
    editor.current = view;
    return () => { editor.current = null; view.destroy(); };
  }, []);

  useLayoutEffect(() => {
    const view = editor.current;
    if (!targetLine || !view || targetLine.line < 1 || targetLine.line > view.state.doc.lines) return;
    const from = view.state.doc.line(targetLine.line).from;
    view.dispatch({ selection: { anchor: from }, effects: EditorView.scrollIntoView(from, { y: "center" }) });
    view.focus();
  }, [targetLine]);

  return <div className="source-editor" ref={host} />;
}
