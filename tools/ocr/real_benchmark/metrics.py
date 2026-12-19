"""Comprehensive OCR evaluation metrics for real handwritten math notes (Section 9).

Distinguishes syntactically equivalent LaTeX forms from mathematical meaning
changes and computes:
- Raw & canonicalized CER / WER
- Mathematical symbol accuracy (P/R/F1)
- Matrix dimension & individual element accuracy
- Minus & plus sign accuracy (and sign-flip detection)
- Subscript & superscript accuracy
- Piecewise (`cases`) condition & value accuracy
- Omissions & hallucinations (token & block level)
- LaTeX / KaTeX syntax validity (via production validateLatexDocument)
- Block reading-order preservation (Kendall tau & LCS ratio)
- Illegible / uncertainty fragment marking accuracy
- Inference latency & VRAM / RAM summaries
"""

from __future__ import annotations

import json
import re
import subprocess
import unicodedata
from collections import Counter
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[3]
LATEX_VALIDATOR_MJS = REPO_ROOT / "tools" / "ocr" / "validate_latex_batch.mjs"


# ---------------------------------------------------------------------------
# 1. LaTeX syntactic canonicalization (equivalence vs mathematical change)
# ---------------------------------------------------------------------------

_EQUIVALENT_COMMANDS: list[tuple[re.Pattern[str], str]] = [
    (re.compile(r"\\leq\b"), r"\\le"),
    (re.compile(r"\\geq\b"), r"\\ge"),
    (re.compile(r"\\neq\b"), r"\\ne"),
    (re.compile(r"\\rightarrow\b"), r"\\to"),
    (re.compile(r"\\longrightarrow\b"), r"\\to"),
    (re.compile(r"\\implies\b"), r"\\Rightarrow"),
    (re.compile(r"\\iff\b"), r"\\Leftrightarrow"),
    (re.compile(r"\\dfrac\b"), r"\\frac"),
    (re.compile(r"\\tfrac\b"), r"\\frac"),
    (re.compile(r"\\cfrac\b"), r"\\frac"),
    (re.compile(r"\\mbox\b"), r"\\text"),
    (re.compile(r"\\mathrm\b"), r"\\text"),
    (re.compile(r"\\operatorname\b"), r"\\text"),
    (re.compile(r"\\varepsilon\b"), r"\\epsilon"),
    (re.compile(r"\\varphi\b"), r"\\phi"),
    (re.compile(r"\\emptyset\b"), r"\\varnothing"),
    (re.compile(r"\\left\s*([(\[\{|\\.])"), r"\1"),
    (re.compile(r"\\right\s*([\)\]\}\|\\.])"), r"\1"),
    (re.compile(r"\\(?:big|Big|bigg|Bigg)[lr]?\s*([(\[\)\]\}\|])"), r"\1"),
    (re.compile(r"\\,|\\;|\\:|\\!|\\quad|\\qquad"), " "),
    (re.compile(r"\\displaystyle\b|\\textstyle\b"), ""),
]

_UNICODE_MATH_MAP = str.maketrans({
    "−": "-",
    "–": "-",
    "—": "-",
    "×": r"\times ",
    "·": r"\cdot ",
    "≤": r"\le ",
    "≥": r"\ge ",
    "≠": r"\ne ",
    "∞": r"\infty ",
    "→": r"\to ",
    "⇒": r"\Rightarrow ",
    "⇔": r"\Leftrightarrow ",
    "∈": r"\in ",
    "∉": r"\notin ",
    "⊂": r"\subset ",
    "⊆": r"\subseteq ",
    "∪": r"\cup ",
    "∩": r"\cap ",
    "∀": r"\forall ",
    "∃": r"\exists ",
    "σ": r"\sigma ",
    "μ": r"\mu ",
    "λ": r"\lambda ",
    "α": r"\alpha ",
    "β": r"\beta ",
    "γ": r"\gamma ",
    "δ": r"\delta ",
    "ε": r"\epsilon ",
    "φ": r"\phi ",
    "π": r"\pi ",
    "Ω": r"\Omega ",
    "Σ": r"\Sigma ",
})


def canonicalize_latex(text: str) -> str:
    """Normalize syntactically equivalent LaTeX notations while strictly
    preserving mathematical meaning (numbers, signs, operators, exponents,
    subscripts, matrix entries, inequalities, Polish words, and author errors).
    """
    s = unicodedata.normalize("NFC", text)
    s = s.replace("\r\n", "\n")
    s = s.translate(_UNICODE_MATH_MAP)
    # Normalize display math wrappers \[ ... \] and $$ ... $$ to a canonical marker
    s = re.sub(r"\\\[|\\\]|\$\$", " ", s)
    s = re.sub(r"\\\(|\\\)", " ", s)
    for pat, repl in _EQUIVALENT_COMMANDS:
        s = pat.sub(repl, s)
    # Single-token braces in sub/superscripts: x^{2} == x^2, a_{n} == a_n, A^{+} == A^+
    s = re.sub(r"([_^])\{([A-Za-z0-9+\-*'])\}", r"\1\2", s)
    # Collapse redundant whitespace
    s = re.sub(r"[ \t]+", " ", s)
    s = re.sub(r"\n{2,}", "\n", s)
    # Normalize spaces around common punctuation/operators without touching signs
    s = re.sub(r"\s*([=<>(),;])\s*", r" \1 ", s)
    s = re.sub(r"\s+", " ", s).strip()
    return s


# ---------------------------------------------------------------------------
# 2. Edit distance, CER & WER
# ---------------------------------------------------------------------------

def levenshtein(seq_a: list[Any] | str, seq_b: list[Any] | str) -> int:
    n, m = len(seq_a), len(seq_b)
    if n == 0:
        return m
    if m == 0:
        return n
    prev = list(range(m + 1))
    curr = [0] * (m + 1)
    for i in range(1, n + 1):
        curr[0] = i
        ai = seq_a[i - 1]
        for j in range(1, m + 1):
            cost = 0 if ai == seq_b[j - 1] else 1
            curr[j] = min(prev[j] + 1, curr[j - 1] + 1, prev[j - 1] + cost)
        prev, curr = curr, prev
    return prev[m]


def tokenize_latex(text: str) -> list[str]:
    """Tokenize LaTeX + Polish prose into atomic tokens (commands, words, numbers, operators)."""
    pattern = re.compile(
        r"\\[A-Za-z]+|\\[^A-Za-z\s]|[0-9]+(?:[.,][0-9]+)?|[A-Za-zĄĆĘŁŃÓŚŹŻąćęłńóśźż]+|[^\s]"
    )
    return pattern.findall(unicodedata.normalize("NFC", text))


def compute_cer_wer(reference: str, hypothesis: str) -> dict[str, float]:
    ref_raw = unicodedata.normalize("NFC", reference).strip()
    hyp_raw = unicodedata.normalize("NFC", hypothesis).strip()
    ref_can = canonicalize_latex(reference)
    hyp_can = canonicalize_latex(hypothesis)

    cer_raw = levenshtein(ref_raw, hyp_raw) / max(1, len(ref_raw))
    cer_can = levenshtein(ref_can, hyp_can) / max(1, len(ref_can))

    ref_words_raw = ref_raw.split()
    hyp_words_raw = hyp_raw.split()
    wer_raw = levenshtein(ref_words_raw, hyp_words_raw) / max(1, len(ref_words_raw))

    ref_toks_can = tokenize_latex(ref_can)
    hyp_toks_can = tokenize_latex(hyp_can)
    wer_can = levenshtein(ref_toks_can, hyp_toks_can) / max(1, len(ref_toks_can))

    return {
        "cerRaw": round(cer_raw, 4),
        "cerCanonical": round(cer_can, 4),
        "werRaw": round(wer_raw, 4),
        "werCanonical": round(wer_can, 4),
        "syntacticEquivalenceGainCer": round(max(0.0, cer_raw - cer_can), 4),
    }


# ---------------------------------------------------------------------------
# 3. Multiset P/R/F1 helper
# ---------------------------------------------------------------------------

def _multiset_prf(ref_items: list[str], hyp_items: list[str]) -> dict[str, Any]:
    ref_c = Counter(ref_items)
    hyp_c = Counter(hyp_items)
    matched = sum((ref_c & hyp_c).values())
    ref_total = sum(ref_c.values())
    hyp_total = sum(hyp_c.values())
    if ref_total == 0 and hyp_total == 0:
        return {"matched": 0, "refTotal": 0, "hypTotal": 0, "precision": None, "recall": None, "f1": None}
    precision = matched / hyp_total if hyp_total > 0 else 0.0
    recall = matched / ref_total if ref_total > 0 else 0.0
    f1 = (2 * precision * recall / (precision + recall)) if (precision + recall) > 0 else 0.0
    return {
        "matched": matched,
        "refTotal": ref_total,
        "hypTotal": hyp_total,
        "precision": round(precision, 4),
        "recall": round(recall, 4),
        "f1": round(f1, 4),
    }


# ---------------------------------------------------------------------------
# 4. Mathematical symbols, signs, sub/superscripts, matrices, piecewise cases
# ---------------------------------------------------------------------------

_MATH_SYMBOL_PAT = re.compile(
    r"\\(?:frac|sqrt|sum|int|iint|iiint|oint|prod|lim|limsup|liminf|inf|sup|max|min|det|tr|rank|ker|im|dim|"
    r"in|notin|subset|subseteq|supset|supseteq|cup|cap|bigcup|bigcap|setminus|varnothing|"
    r"le|ge|ne|approx|equiv|sim|cong|propto|perp|parallel|"
    r"to|Rightarrow|Leftarrow|Leftrightarrow|mapsto|forall|exists|neg|land|lor|"
    r"cdot|times|otimes|oplus|circ|pm|mp|partial|nabla|infty|cancel|"
    r"mathbb\{[A-Za-z]\}|mathcal\{[A-Za-z]\}|"
    r"alpha|beta|gamma|delta|epsilon|zeta|eta|theta|iota|kappa|lambda|mu|nu|xi|pi|rho|sigma|tau|upsilon|phi|chi|psi|omega|"
    r"Gamma|Delta|Theta|Lambda|Xi|Pi|Sigma|Phi|Psi|Omega)\b"
    r"|[=<>!+\-*/|]"
)


def extract_math_symbols(latex: str) -> list[str]:
    can = canonicalize_latex(latex)
    # Strip LaTeX comments before scanning symbols
    no_comments = "\n".join(line.split("%", 1)[0] for line in can.splitlines())
    return _MATH_SYMBOL_PAT.findall(no_comments)


def extract_plus_minus_signs(latex: str) -> list[str]:
    can = canonicalize_latex(latex)
    no_comments = "\n".join(line.split("%", 1)[0] for line in can.splitlines())
    # Ignore \pm/\mp commands already counted separately, capture explicit + and -
    cleaned = re.sub(r"\\text\{[^}]*\}", " ", no_comments)
    return re.findall(r"[+\-]", cleaned)


def _extract_balanced_group(text: str, pos: int) -> tuple[str, int]:
    if pos >= len(text):
        return ("", pos)
    if text[pos] == "{":
        depth = 0
        start = pos + 1
        i = pos
        while i < len(text):
            if text[i] == "{":
                depth += 1
            elif text[i] == "}":
                depth -= 1
                if depth == 0:
                    return (text[start:i].strip(), i + 1)
            i += 1
        return (text[start:].strip(), len(text))
    if text[pos] == "\\":
        m = re.match(r"\\[A-Za-z]+", text[pos:])
        if m:
            return (m.group(0), pos + len(m.group(0)))
    return (text[pos], pos + 1)


def extract_scripts(latex: str) -> tuple[list[str], list[str]]:
    can = canonicalize_latex(latex)
    no_comments = "\n".join(line.split("%", 1)[0] for line in can.splitlines())
    subs: list[str] = []
    sups: list[str] = []
    i = 0
    while i < len(no_comments):
        ch = no_comments[i]
        if ch in ("_", "^") and (i == 0 or no_comments[i - 1] != "\\"):
            val, nxt = _extract_balanced_group(no_comments, i + 1)
            if val:
                if ch == "_":
                    subs.append(canonicalize_latex(val))
                else:
                    sups.append(canonicalize_latex(val))
            i = nxt
            continue
        i += 1
    return subs, sups


_MATRIX_ENV_RE = re.compile(
    r"\\begin\{(pmatrix|bmatrix|Bmatrix|vmatrix|Vmatrix|matrix|smallmatrix|array)\}"
    r"(?:\{[^}]*\})?"
    r"(.*?)"
    r"\\end\{\1\}",
    re.DOTALL,
)


def extract_matrices(latex: str) -> list[list[list[str]]]:
    matrices: list[list[list[str]]] = []
    for m in _MATRIX_ENV_RE.finditer(latex):
        body = m.group(2).strip()
        body = re.sub(r"\\hline\b", "", body)
        raw_rows = [r.strip() for r in re.split(r"\\\\", body) if r.strip()]
        grid = []
        for row in raw_rows:
            cells = [canonicalize_latex(c) for c in row.split("&")]
            if any(cells):
                grid.append(cells)
        if grid:
            matrices.append(grid)
    return matrices


def score_matrices(ref_latex: str, hyp_latex: str) -> dict[str, Any]:
    ref_mats = extract_matrices(ref_latex)
    hyp_mats = extract_matrices(hyp_latex)
    if not ref_mats and not hyp_mats:
        return {
            "refMatrices": 0,
            "hypMatrices": 0,
            "dimensionMatches": 0,
            "cellMatched": 0,
            "cellRefTotal": 0,
            "cellAccuracy": None,
        }
    dim_matches = 0
    cell_matched = 0
    cell_ref_total = sum(len(r) for mat in ref_mats for r in mat)
    for idx, rmat in enumerate(ref_mats):
        if idx >= len(hyp_mats):
            continue
        hmat = hyp_mats[idx]
        r_shape = (len(rmat), max((len(r) for r in rmat), default=0))
        h_shape = (len(hmat), max((len(r) for r in hmat), default=0))
        if r_shape == h_shape:
            dim_matches += 1
        for ri, rrow in enumerate(rmat):
            if ri >= len(hmat):
                continue
            for ci, rcell in enumerate(rrow):
                if ci < len(hmat[ri]) and hmat[ri][ci] == rcell:
                    cell_matched += 1
    return {
        "refMatrices": len(ref_mats),
        "hypMatrices": len(hyp_mats),
        "dimensionMatches": dim_matches,
        "cellMatched": cell_matched,
        "cellRefTotal": cell_ref_total,
        "cellAccuracy": round(cell_matched / cell_ref_total, 4) if cell_ref_total > 0 else None,
    }


_CASES_ENV_RE = re.compile(r"\\begin\{(cases|dcases)\}(.*?)\\end\{\1\}", re.DOTALL)


def extract_piecewise_conditions(latex: str) -> list[tuple[str, str]]:
    pairs: list[tuple[str, str]] = []
    for m in _CASES_ENV_RE.finditer(latex):
        body = m.group(2).strip()
        for row in re.split(r"\\\\", body):
            row = row.strip()
            if not row:
                continue
            parts = row.split("&", 1)
            val = canonicalize_latex(parts[0])
            cond = canonicalize_latex(parts[1]) if len(parts) > 1 else ""
            pairs.append((val, cond))
    return pairs


def score_piecewise(ref_latex: str, hyp_latex: str) -> dict[str, Any]:
    ref_cases = extract_piecewise_conditions(ref_latex)
    hyp_cases = extract_piecewise_conditions(hyp_latex)
    if not ref_cases and not hyp_cases:
        return {"refBranches": 0, "hypBranches": 0, "conditionF1": None, "branchExactF1": None}
    cond_prf = _multiset_prf([c for _, c in ref_cases if c], [c for _, c in hyp_cases if c])
    exact_prf = _multiset_prf(
        [f"{v} || {c}" for v, c in ref_cases],
        [f"{v} || {c}" for v, c in hyp_cases],
    )
    return {
        "refBranches": len(ref_cases),
        "hypBranches": len(hyp_cases),
        "conditionF1": cond_prf["f1"],
        "branchExactF1": exact_prf["f1"],
    }


# ---------------------------------------------------------------------------
# 5. Omissions, hallucinations, block order, illegible marking
# ---------------------------------------------------------------------------

def score_omissions_hallucinations(ref_latex: str, hyp_latex: str) -> dict[str, Any]:
    ref_toks = tokenize_latex(canonicalize_latex(ref_latex))
    hyp_toks = tokenize_latex(canonicalize_latex(hyp_latex))
    ref_c = Counter(ref_toks)
    hyp_c = Counter(hyp_toks)
    omitted = sum((ref_c - hyp_c).values())
    hallucinated = sum((hyp_c - ref_c).values())
    return {
        "refTokens": len(ref_toks),
        "hypTokens": len(hyp_toks),
        "omittedTokens": omitted,
        "omissionRate": round(omitted / max(1, len(ref_toks)), 4),
        "hallucinatedTokens": hallucinated,
        "hallucinationRate": round(hallucinated / max(1, len(hyp_toks)), 4) if hyp_toks else 0.0,
    }


def _split_blocks(latex: str, blocks: list[dict[str, Any]] | None = None) -> list[str]:
    if blocks:
        return [canonicalize_latex(str(b.get("content", ""))) for b in blocks if str(b.get("content", "")).strip()]
    raw_parts = [p.strip() for p in re.split(r"\n\s*\n", latex) if p.strip()]
    return [canonicalize_latex(p) for p in raw_parts if canonicalize_latex(p)]


def score_block_order(
    ref_latex: str,
    hyp_latex: str,
    ref_blocks: list[dict[str, Any]] | None = None,
    hyp_blocks: list[dict[str, Any]] | None = None,
) -> dict[str, Any]:
    r_blocks = _split_blocks(ref_latex, ref_blocks)
    h_blocks = _split_blocks(hyp_latex, hyp_blocks)
    if len(r_blocks) < 2 or not h_blocks:
        return {
            "refBlockCount": len(r_blocks),
            "hypBlockCount": len(h_blocks),
            "matchedBlocks": min(len(r_blocks), len(h_blocks)) if r_blocks and h_blocks else 0,
            "orderPreservation": 1.0 if len(r_blocks) <= 1 and len(h_blocks) == len(r_blocks) else None,
        }

    # Greedy best match of each ref block to a distinct hyp block by token Jaccard
    used: set[int] = set()
    matched_positions: list[int] = []
    h_sets = [set(tokenize_latex(b)) for b in h_blocks]
    for rb in r_blocks:
        r_set = set(tokenize_latex(rb))
        if not r_set:
            continue
        best_j = -1
        best_sim = 0.0
        for j, h_set in enumerate(h_sets):
            if j in used or not h_set:
                continue
            sim = len(r_set & h_set) / max(1, len(r_set | h_set))
            if sim > best_sim:
                best_sim = sim
                best_j = j
        if best_j >= 0 and best_sim >= 0.25:
            used.add(best_j)
            matched_positions.append(best_j)

    if len(matched_positions) < 2:
        return {
            "refBlockCount": len(r_blocks),
            "hypBlockCount": len(h_blocks),
            "matchedBlocks": len(matched_positions),
            "orderPreservation": 1.0 if len(matched_positions) == 1 else 0.0,
        }
    concordant = 0
    total_pairs = 0
    for i in range(len(matched_positions)):
        for j in range(i + 1, len(matched_positions)):
            total_pairs += 1
            if matched_positions[i] < matched_positions[j]:
                concordant += 1
    return {
        "refBlockCount": len(r_blocks),
        "hypBlockCount": len(h_blocks),
        "matchedBlocks": len(matched_positions),
        "orderPreservation": round(concordant / total_pairs, 4),
    }


_ILLEGIBLE_MARKER_RE = re.compile(
    r"\[nieczytelne:|\[niepewność|\[unclear|\[unreadable|\[illegible|\[cropped|\\text\{\s*\?\s*\}",
    re.IGNORECASE,
)


def count_illegible_markers(latex: str, transcript: dict[str, Any] | None = None) -> int:
    count = len(_ILLEGIBLE_MARKER_RE.findall(latex))
    if transcript:
        blk_count = sum(1 for b in transcript.get("blocks", []) if b.get("kind") == "illegible")
        unc_count = len(transcript.get("uncertainties", []))
        count = max(count, blk_count + unc_count)
    return count


# ---------------------------------------------------------------------------
# 6. Production LaTeX / KaTeX batch validation bridge
# ---------------------------------------------------------------------------

def validate_latex_batch(items: list[dict[str, str]]) -> dict[str, dict[str, Any]]:
    if not items:
        return {}
    proc = subprocess.run(
        ["node", str(LATEX_VALIDATOR_MJS)],
        input=json.dumps(items, ensure_ascii=False),
        text=True,
        capture_output=True,
        check=True,
        timeout=60,
    )
    rows = json.loads(proc.stdout)
    return {row["id"]: row for row in rows}


# ---------------------------------------------------------------------------
# 7. Combined sample & run scorer
# ---------------------------------------------------------------------------

def extract_fractions(latex: str) -> list[str]:
    """Compare numerator/denominator groups including nested fractions."""
    canonical = canonicalize_latex(latex)
    fractions = []
    for match in re.finditer(r"\\frac\s*\{", canonical):
        numerator, end = _extract_balanced_group(canonical, match.end() - 1)
        if end < len(canonical) and canonical[end] == "{":
            denominator, _ = _extract_balanced_group(canonical, end)
            fractions.append(numerator + "\0" + denominator)
    return fractions


def score_pair(
    ref_latex: str,
    hyp_latex: str,
    *,
    ref_blocks: list[dict[str, Any]] | None = None,
    hyp_transcript: dict[str, Any] | None = None,
    ref_illegible_count: int | None = None,
    syntax_info: dict[str, Any] | None = None,
) -> dict[str, Any]:
    cer_wer = compute_cer_wer(ref_latex, hyp_latex)
    sym_prf = _multiset_prf(extract_math_symbols(ref_latex), extract_math_symbols(hyp_latex))
    sign_prf = _multiset_prf(extract_plus_minus_signs(ref_latex), extract_plus_minus_signs(hyp_latex))
    ref_subs, ref_sups = extract_scripts(ref_latex)
    hyp_subs, hyp_sups = extract_scripts(hyp_latex)
    sub_prf = _multiset_prf(ref_subs, hyp_subs)
    sup_prf = _multiset_prf(ref_sups, hyp_sups)
    mat_score = score_matrices(ref_latex, hyp_latex)
    pw_score = score_piecewise(ref_latex, hyp_latex)
    om_hal = score_omissions_hallucinations(ref_latex, hyp_latex)
    order_score = score_block_order(
        ref_latex,
        hyp_latex,
        ref_blocks=ref_blocks,
        hyp_blocks=hyp_transcript.get("blocks") if hyp_transcript else None,
    )
    ref_illeg = ref_illegible_count if ref_illegible_count is not None else count_illegible_markers(ref_latex)
    hyp_illeg = count_illegible_markers(hyp_latex, hyp_transcript)

    return {
        "cerWer": cer_wer,
        "mathSymbols": sym_prf,
        "plusMinusSigns": sign_prf,
        "subscripts": sub_prf,
        "superscripts": sup_prf,
        "matrices": mat_score,
        "fractions": _multiset_prf(extract_fractions(ref_latex), extract_fractions(hyp_latex)),
        "piecewise": pw_score,
        "omissionsHallucinations": om_hal,
        "blockOrder": order_score,
        "illegibleMarking": {
            "refCount": ref_illeg,
            "hypCount": hyp_illeg,
            "markedWhenNeeded": (hyp_illeg > 0) if ref_illeg > 0 else None,
        },
        "latexSyntax": syntax_info,
    }


def summarize_technical_run(run_items: list[dict[str, Any]]) -> dict[str, Any]:
    """Produce strictly non-sensitive aggregate technical metrics (safe for GitHub)."""
    n = len(run_items)
    if n == 0:
        return {"count": 0}
    durations = [x["durationMs"] for x in run_items if x.get("durationMs") is not None]
    vram_peaks = [x["vramPeakMiB"] for x in run_items if x.get("vramPeakMiB") is not None]
    ram_peaks = [x["ramPeakMiB"] for x in run_items if x.get("ramPeakMiB") is not None]
    eval_toks = [x["evalCount"] for x in run_items if x.get("evalCount") is not None]
    prompt_toks = [x["promptEvalCount"] for x in run_items if x.get("promptEvalCount") is not None]

    return {
        "count": n,
        "jsonValidCount": sum(1 for x in run_items if x.get("jsonValid")),
        "rawSyntaxValidCount": sum(
            1 for x in run_items if x.get("jsonValid") and x.get("rawSyntax", {}).get("syntaxValid")
        ),
        "rawKatexCleanCount": sum(
            1 for x in run_items if x.get("jsonValid") and x.get("rawSyntax", {}).get("katexRenderClean")
        ),
        "normSyntaxValidCount": sum(
            1 for x in run_items if x.get("jsonValid") and x.get("normSyntax", {}).get("syntaxValid")
        ),
        "normKatexCleanCount": sum(
            1 for x in run_items if x.get("jsonValid") and x.get("normSyntax", {}).get("katexRenderClean")
        ),
        "totalBlocks": sum(x.get("blockCount", 0) for x in run_items),
        "totalMathBlocks": sum(x.get("mathBlockCount", 0) for x in run_items),
        "totalIllegibleBlocks": sum(x.get("illegibleBlockCount", 0) for x in run_items),
        "totalUncertainties": sum(x.get("uncertaintyCount", 0) for x in run_items),
        "totalMatricesDetected": sum(x.get("matrixCount", 0) for x in run_items),
        "totalPiecewiseDetected": sum(x.get("piecewiseCount", 0) for x in run_items),
        "totalOutputChars": sum(x.get("outputChars", 0) for x in run_items),
        "doneReasons": dict(Counter(str(x.get("doneReason")) for x in run_items)),
        "avgDurationMs": round(sum(durations) / len(durations)) if durations else None,
        "minDurationMs": min(durations) if durations else None,
        "maxDurationMs": max(durations) if durations else None,
        "avgPromptTokens": round(sum(prompt_toks) / len(prompt_toks)) if prompt_toks else None,
        "avgEvalTokens": round(sum(eval_toks) / len(eval_toks)) if eval_toks else None,
        "peakVramMiB": round(max(vram_peaks), 1) if vram_peaks else None,
        "peakRamMiB": round(max(ram_peaks), 1) if ram_peaks else None,
    }
