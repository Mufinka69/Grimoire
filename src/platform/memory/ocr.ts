import type { LocalOcrAdapter, OcrProposal } from "../contracts/ocr";

const fixtures = new Map<string, Omit<OcrProposal, "origin"> & { id: string }>([
  ["3a43d9b31a877c2d6e923a254e067b7746269e367a4261bac2dba5725124f7c7", {
    id: "pl-03",
    latex: String.raw`W dowodzie użyję dwóch równości.

\[\begin{aligned}a_{2}+1&=3\\a_{2}&=2\end{aligned}\]

Łatwy fragment.`,
    uncertainties: [{
      label: "Nieczytelny znak na marginesie",
      bounds: { x: 655 / 960, y: 249 / 720, width: 62 / 960, height: 49 / 720 },
    }],
  }],
  ["04c6da5f5d7d73338807961144a1c9918f9a146870c29c32aad4d2bf7ab8c92a", {
    id: "pl-04",
    latex: String.raw`Zapiszę ułamek i błędną równość.

\[\frac{1}{\frac{1}{2}}=3\]

Łatwy fragment.`,
    uncertainties: [],
  }],
]);

export const fixtureOcr: LocalOcrAdapter = {
  execution: "local",
  async transcribe(source, signal) {
    signal.throwIfAborted();
    const fixture = fixtures.get(source.sha256);
    if (!fixture || source.mediaType !== "image/png" || source.width !== 960 || source.height !== 720) return null;
    const { id, latex, uncertainties } = fixture;
    return {
      latex,
      uncertainties,
      origin: { adapterId: "fixture-v7", fixtureId: id, fixtureVersion: "0.1.0", sourceSha256: source.sha256 },
    };
  },
};
