import { memo, useDeferredValue, useMemo, useState } from "react";
import { environmentHint, previewBlocks, renderFormula } from "./latexPreview";
import "katex/dist/katex.min.css";

const pageSize = 60;

const Formula = memo(function Formula({ source, formula, display, closed }: {
  source: string;
  formula: string;
  display: boolean;
  closed: boolean;
}) {
  const rendered = renderFormula(formula, display, closed);
  if ("error" in rendered) {
    return (
      <span className="formula-error" data-diagnostic={rendered.code} data-category={rendered.category}>
        <code>{source}</code>
        <span className="formula-diagnostic">
          {rendered.error}
          {rendered.hint ? ` ${rendered.hint}` : ""}
        </span>
      </span>
    );
  }
  return <span className={display ? "formula-display" : undefined} dangerouslySetInnerHTML={{ __html: rendered.html }} />;
});

const UnsupportedEnvironment = memo(function UnsupportedEnvironment({
  source,
  environment,
  closed,
}: {
  source: string;
  environment: string;
  closed: boolean;
}) {
  return (
    <span
      className="formula-error formula-unsupported-env"
      data-diagnostic={closed ? "unsupportedEnvironment" : "unclosedEnvironment"}
      data-category={closed ? "unsupported" : "syntax"}
    >
      <span className="formula-diagnostic">
        {closed
          ? `Poprawne środowisko LaTeX \\begin{${environment}} nie jest obsługiwane przez podgląd KaTeX. ${environmentHint(environment)}`
          : `Brakuje zamknięcia \\end{${environment}} (oraz środowisko nie jest obsługiwane przez KaTeX).`}
      </span>
      <code>{source}</code>
    </span>
  );
});

export function NotePreview({ source }: { source: string }) {
  const deferred = useDeferredValue(source);
  const [limit, setLimit] = useState(pageSize);
  const blocks = useMemo(() => previewBlocks(deferred), [deferred]);
  const occurrences = new Map<string, number>();
  return (
    <section className="note-preview" aria-labelledby="preview-title">
      <header><h3 id="preview-title">Podgląd</h3></header>
      <div className="preview-paper">
        {!deferred && <p className="preview-empty">Podgląd pojawi się po wpisaniu treści.</p>}
        {blocks.slice(0, limit).map((block) => {
          const identity = JSON.stringify([block.kind, block.source]);
          const occurrence = (occurrences.get(identity) ?? 0) + 1;
          occurrences.set(identity, occurrence);
          const key = `${identity}:${occurrence}`;
          if (block.kind === "text") return <span key={key}>{block.source}</span>;
          if (block.kind === "unsupportedEnv") {
            return <UnsupportedEnvironment key={key} source={block.source} environment={block.environment} closed={block.closed} />;
          }
          return <Formula key={key} {...block} />;
        })}
        {blocks.length > limit && (
          <button type="button" className="preview-more" onClick={() => setLimit(limit + pageSize)}>Pokaż dalsze fragmenty</button>
        )}
      </div>
    </section>
  );
}
