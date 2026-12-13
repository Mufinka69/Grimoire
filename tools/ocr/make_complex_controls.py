"""Generate synthetic complex-math OCR controls (v0.2.0-complex).

Covers mathematical sign/value tables with inequalities and Polish headers,
matrices, piecewise functions, definite integrals, nested fractions with
intentional author errors, sums/limits with indices and Polish diacritics,
and obscured illegible fragments. Uses strictly local system fonts and zero
private notes.
"""

import argparse
import hashlib
import json
import random
from pathlib import Path
from unicodedata import normalize

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parents[2] / "tests/fixtures/ocr/v0.2.0-complex"
SIZE = (1120, 760)
TEXT_FONT = "/usr/share/fonts/liberation/LiberationSerif-Regular.ttf"
SCRIPT_FONT = "/usr/share/fonts/gsfonts/Z003-MediumItalic.otf"
TEXT_ITALIC_FONT = "/usr/share/fonts/liberation/LiberationSerif-Italic.ttf"
MATH_FONT = "/usr/share/fonts/noto/NotoSansMath-Regular.ttf"


def make_paper(seed: int) -> tuple[Image.Image, ImageDraw.ImageDraw]:
    paper = Image.new("RGB", SIZE, "#fbf8ef")
    draw = ImageDraw.Draw(paper)
    for y in range(28, SIZE[1], 36):
        draw.line((0, y, SIZE[0], y), fill="#e7e9df", width=1)
    draw.line((68, 0, 68, SIZE[1]), fill="#e6c8bc", width=2)
    return paper, draw


def draw_text(draw: ImageDraw.ImageDraw, text: str, x: int, y: int, size: int = 38,
              font_path: str = TEXT_FONT, fill: str = "#1c283d", anchor: str = "ls") -> float:
    font = ImageFont.truetype(font_path, size)
    draw.text((x, y), text, font=font, fill=fill, anchor=anchor)
    return x + font.getlength(text)


def draw_centered(draw: ImageDraw.ImageDraw, text: str, cx: int, cy: int, size: int = 30,
                  font_path: str = MATH_FONT, fill: str = "#1c283d") -> None:
    if "^" not in text and "_" not in text:
        font = ImageFont.truetype(font_path, size)
        draw.text((cx, cy), text, font=font, fill=fill, anchor="mm")
        return
    base_font = ImageFont.truetype(font_path, size)
    script_font = ImageFont.truetype(font_path, max(14, round(size * 0.60)))
    parts: list[tuple[str, str]] = []
    i = 0
    while i < len(text):
        if text[i] in ("^", "_") and i + 1 < len(text):
            kind = "sup" if text[i] == "^" else "sub"
            if text[i + 1] == "{" and "}" in text[i + 2:]:
                end = text.index("}", i + 2)
                parts.append((text[i + 2:end], kind))
                i = end + 1
            else:
                parts.append((text[i + 1], kind))
                i += 2
        else:
            parts.append((text[i], "base"))
            i += 1
    total_w = sum((base_font if kind == "base" else script_font).getlength(chunk) for chunk, kind in parts)
    x = cx - total_w / 2
    baseline = cy + size * 0.32
    for chunk, kind in parts:
        if kind == "sup":
            draw.text((x, baseline - size * 0.42), chunk, font=script_font, fill=fill, anchor="ls")
            x += script_font.getlength(chunk)
        elif kind == "sub":
            draw.text((x, baseline + size * 0.22), chunk, font=script_font, fill=fill, anchor="ls")
            x += script_font.getlength(chunk)
        else:
            draw.text((x, baseline), chunk, font=base_font, fill=fill, anchor="ls")
            x += base_font.getlength(chunk)


def draw_math_sup(draw: ImageDraw.ImageDraw, base: str, sup: str, tail: str, x: float, y: float,
                  size: int = 42, fill: str = "#1c283d") -> float:
    x = draw_text(draw, base, round(x), round(y), size, MATH_FONT, fill)
    x = draw_text(draw, sup, round(x + 1), round(y - size * 0.42), max(16, round(size * 0.62)), MATH_FONT, fill)
    if tail:
        x = draw_text(draw, tail, round(x + 2), round(y), size, MATH_FONT, fill)
    return x


def draw_grid_table(draw: ImageDraw.ImageDraw, x0: int, y0: int, col_widths: list[int],
                    row_heights: list[int], cells: list[list[tuple[str, str]]],
                    ink: str = "#1c283d") -> None:
    total_w = sum(col_widths)
    total_h = sum(row_heights)
    # Outer border + inner lines
    y = y0
    for r, rh in enumerate(row_heights):
        draw.line((x0, y, x0 + total_w, y), fill=ink, width=3 if r in (0, 1) else 2)
        y += rh
    draw.line((x0, y, x0 + total_w, y), fill=ink, width=3)

    x = x0
    for c, cw in enumerate(col_widths):
        draw.line((x, y0, x, y0 + total_h), fill=ink, width=3 if c in (0, 1) else 2)
        x += cw
    draw.line((x, y0, x, y0 + total_h), fill=ink, width=3)

    y = y0
    for r, rh in enumerate(row_heights):
        x = x0
        for c, cw in enumerate(col_widths):
            text, kind = cells[r][c]
            font_path = TEXT_FONT if kind == "text" else MATH_FONT
            font_size = 27 if len(text) > 10 else 31
            draw_centered(draw, text, x + cw // 2, y + rh // 2, size=font_size, font_path=font_path, fill=ink)
            x += cw
        y += rh


def build_samples() -> list[tuple[Image.Image, dict]]:
    samples: list[tuple[Image.Image, dict]] = []

    # 1. Sign table with Polish headers and strict/compound inequalities
    paper, draw = make_paper(1)
    ink = "#1d2f52"
    draw_text(draw, "Tabela znaków pochodnej i monotoniczności funkcji.", 96, 120, 40, TEXT_FONT, ink)
    draw_grid_table(
        draw,
        x0=96,
        y0=190,
        col_widths=[190, 180, 145, 225, 180],
        row_heights=[88, 88, 88],
        cells=[
            [("Przedział", "text"), ("x < −1", "math"), ("x = −1", "math"), ("−1 < x < 2", "math"), ("x > 2", "math")],
            [("Znak f'(x)", "text"), ("−", "math"), ("0", "math"), ("+", "math"), ("−", "math")],
            [("Monotoniczność", "text"), ("maleje", "text"), ("min", "text"), ("rośnie", "text"), ("maleje", "text")],
        ],
        ink=ink,
    )
    draw_text(draw, "Wniosek: minimum lokalne dla x = −1.", 96, 560, 36, TEXT_FONT, ink)
    samples.append((paper, {
        "id": "cx-01-table-signs",
        "category": "tabela-znaków",
        "description": "Tabela znaków pochodnej z polskimi nagłówkami i nierównościami",
        "expectedPolishWords": ["Tabela", "znaków", "pochodnej", "monotoniczności", "Przedział", "maleje", "rośnie", "Wniosek"],
        "requiredMathTokens": [
            ["\\begin{array}", "\\begin{tabular}"],
            ["x<-1", "x < -1"],
            ["-1<x<2", "-1 < x < 2"],
            ["x>2", "x > 2"],
            ["f'(x)", "f^{\\prime}(x)"],
        ],
        "authorErrorChecks": [],
        "hasIllegible": False,
        "referenceLatex": (
            "Tabela znaków pochodnej i monotoniczności funkcji.\n\n"
            "\\[\n\\begin{array}{|c|c|c|c|c|}\n\\hline\n"
            "\\text{Przedział} & x < -1 & x = -1 & -1 < x < 2 & x > 2 \\\\\n\\hline\n"
            "\\text{Znak } f'(x) & - & 0 & + & - \\\\\n\\hline\n"
            "\\text{Monotoniczność} & \\text{maleje} & \\text{min} & \\text{rośnie} & \\text{maleje} \\\\\n\\hline\n"
            "\\end{array}\n\\]\n\n"
            "Wniosek: minimum lokalne dla $x = -1$."
        ),
    }))

    # 2. Value table with ≤ / ≥ inequalities and intentional author arithmetic error (2^2 = 5)
    paper, draw = make_paper(2)
    ink = "#1f3447"
    draw_text(draw, "Tabela wartości i błędny rachunek autora.", 96, 120, 40, TEXT_FONT, ink)
    draw_grid_table(
        draw,
        x0=96,
        y0=200,
        col_widths=[220, 220, 250, 220],
        row_heights=[92, 92, 92],
        cells=[
            [("Warunek", "text"), ("x ≤ 0", "math"), ("0 < x ≤ 2", "math"), ("x > 2", "math")],
            [("Wzór", "text"), ("g(x) = −x", "math"), ("g(x) = x^2", "math"), ("g(x) = 2x + 1", "math")],
            [("Przykład", "text"), ("g(−1) = 1", "math"), ("g(2) = 5", "math"), ("g(3) = 7", "math")],
        ],
        ink=ink,
    )
    draw_text(draw, "Uwaga: zapis zachować bez poprawiania błędu.", 96, 580, 36, TEXT_FONT, ink)
    samples.append((paper, {
        "id": "cx-02-table-values-error",
        "category": "tabela-wartości-błąd",
        "description": "Tabela z nierównościami ≤, >, wzorami i błędem autora g(2) = 5",
        "expectedPolishWords": ["Tabela", "wartości", "błędny", "Warunek", "Wzór", "Przykład", "Uwaga"],
        "requiredMathTokens": [
            ["\\begin{array}", "\\begin{tabular}"],
            ["\\le", "\\leq"],
            ["x>2", "x > 2"],
            ["g(2)=5", "g(2) = 5"],
            ["2x+1", "2x + 1"],
        ],
        "authorErrorChecks": [
            {"mustContain": ["g(2)=5", "g(2) = 5", "=5"], "mustNotAutoFix": ["g(2)=4", "g(2) = 4"]}
        ],
        "hasIllegible": False,
        "referenceLatex": (
            "Tabela wartości i błędny rachunek autora.\n\n"
            "\\[\n\\begin{array}{|c|c|c|c|}\n\\hline\n"
            "\\text{Warunek} & x \\le 0 & 0 < x \\le 2 & x > 2 \\\\\n\\hline\n"
            "\\text{Wzór} & g(x) = -x & g(x) = x^2 & g(x) = 2x + 1 \\\\\n\\hline\n"
            "\\text{Przykład} & g(-1) = 1 & g(2) = 5 & g(3) = 7 \\\\\n\\hline\n"
            "\\end{array}\n\\]\n\n"
            "Uwaga: zapis zachować bez poprawiania błędu."
        ),
    }))

    # 3. 3x3 Matrix + determinant
    paper, draw = make_paper(3)
    ink = "#20253a"
    draw_text(draw, "Macierz współczynników układu równań liniowych.", 96, 120, 40, TEXT_FONT, ink)
    draw_text(draw, "A =", 120, 355, 52, MATH_FONT, ink)
    # Left & right square brackets
    draw.line((235, 225, 215, 225, 215, 465, 235, 465), fill=ink, width=4)
    draw.line((525, 225, 545, 225, 545, 465, 525, 465), fill=ink, width=4)
    matrix_rows = [
        ["2", "−1", "0"],
        ["3", "4", "−2"],
        ["1", "0", "5"],
    ]
    for r, row in enumerate(matrix_rows):
        for c, val in enumerate(row):
            draw_centered(draw, val, 275 + c * 105, 265 + r * 80, size=44, font_path=MATH_FONT, fill=ink)
    draw_text(draw, ",   det(A) = 55", 575, 355, 48, MATH_FONT, ink)
    draw_text(draw, "Sprawdzę później poprawność wyznacznika.", 96, 585, 36, TEXT_FONT, ink)
    samples.append((paper, {
        "id": "cx-03-matrix-3x3",
        "category": "macierz",
        "description": "Macierz 3x3 z wyznacznikiem i polskim opisem",
        "expectedPolishWords": ["Macierz", "współczynników", "układu", "równań", "liniowych", "Sprawdzę", "później"],
        "requiredMathTokens": [
            ["\\begin{bmatrix}", "\\begin{pmatrix}", "\\begin{array}"],
            ["-1", "−1"],
            ["-2", "−2"],
            ["55"],
        ],
        "authorErrorChecks": [],
        "hasIllegible": False,
        "referenceLatex": (
            "Macierz współczynników układu równań liniowych.\n\n"
            "\\[\nA = \\begin{bmatrix} 2 & -1 & 0 \\\\ 3 & 4 & -2 \\\\ 1 & 0 & 5 \\end{bmatrix}, \\quad \\det(A) = 55\n\\]\n\n"
            "Sprawdzę później poprawność wyznacznika."
        ),
    }))

    # 4. Piecewise function with Polish conditions and inequalities
    paper, draw = make_paper(4)
    ink = "#1f3a36"
    draw_text(draw, "Funkcja przedziałowa określona trzema wzorami.", 96, 120, 40, TEXT_FONT, ink)
    draw_text(draw, "f(x) =", 115, 355, 50, MATH_FONT, ink)
    # Large crisp curly brace drawn cleanly
    draw.line((282, 220, 265, 232, 265, 330, 248, 345, 265, 360, 265, 458, 282, 470), fill=ink, width=4)
    draw_text(draw, "−2x + 1,", 305, 272, 42, MATH_FONT, ink)
    draw_text(draw, "dla  x < 0", 565, 272, 38, TEXT_FONT, ink)
    draw_math_sup(draw, "x", "2", " − 3,", 305, 358, 42, ink)
    draw_text(draw, "dla  0 ≤ x ≤ 2", 565, 358, 38, MATH_FONT, ink)
    draw_text(draw, "4", 350, 424, 34, MATH_FONT, ink)
    draw.line((325, 434, 392, 434), fill=ink, width=3)
    draw_text(draw, "x", 350, 468, 34, MATH_FONT, ink)
    draw_text(draw, "dla  x > 2", 565, 450, 38, TEXT_FONT, ink)
    draw_text(draw, "Zbadam ciągłość w punktach 0 oraz 2.", 96, 595, 36, TEXT_FONT, ink)
    samples.append((paper, {
        "id": "cx-04-piecewise",
        "category": "funkcja-przedziałowa",
        "description": "Funkcja przedziałowa z klamrą cases, nierównościami i polskim tekstem",
        "expectedPolishWords": ["Funkcja", "przedziałowa", "określona", "dla", "ciągłość"],
        "requiredMathTokens": [
            ["\\begin{cases}"],
            ["-2x+1", "-2x + 1"],
            ["x<0", "x < 0"],
            ["\\le", "\\leq"],
            ["\\frac{4}{x}", "\\dfrac{4}{x}"],
            ["x>2", "x > 2"],
        ],
        "authorErrorChecks": [],
        "hasIllegible": False,
        "referenceLatex": (
            "Funkcja przedziałowa określona trzema wzorami.\n\n"
            "\\[\nf(x) = \\begin{cases} -2x + 1, & \\text{dla } x < 0 \\\\ x^2 - 3, & \\text{dla } 0 \\le x \\le 2 \\\\ \\frac{4}{x}, & \\text{dla } x > 2 \\end{cases}\n\\]\n\n"
            "Zbadam ciągłość w punktach $0$ oraz $2$."
        ),
    }))

    # 5. Definite integral with fraction and indices
    paper, draw = make_paper(5)
    ink = "#212e4a"
    draw_text(draw, "Obliczenie całki oznaczonej z funkcji wymiernej.", 96, 120, 40, TEXT_FONT, ink)
    draw_text(draw, "I", 120, 355, 54, MATH_FONT, ink)
    draw_text(draw, "1", 142, 372, 32, MATH_FONT, ink)
    draw_text(draw, "=", 182, 355, 52, MATH_FONT, ink)
    draw_text(draw, "∫", 245, 365, 96, MATH_FONT, ink)
    draw_text(draw, "1", 302, 286, 30, MATH_FONT, ink)
    draw_text(draw, "0", 282, 412, 30, MATH_FONT, ink)
    draw_math_sup(draw, "x", "2", " + 1", 374, 322, 42, ink)
    draw.line((338, 340, 535, 340), fill=ink, width=3)
    draw_text(draw, "x + 1", 380, 388, 42, MATH_FONT, ink)
    draw_text(draw, "dx", 560, 355, 48, MATH_FONT, ink)
    draw_text(draw, "Wynik podam z dokładnością do ułamka.", 96, 565, 36, TEXT_FONT, ink)
    samples.append((paper, {
        "id": "cx-05-integral",
        "category": "całka",
        "description": "Całka oznaczona z ułamkiem wymiernym i indeksem dolnym",
        "expectedPolishWords": ["Obliczenie", "całki", "oznaczonej", "wymiernej", "dokładnością", "ułamka"],
        "requiredMathTokens": [
            ["\\int"],
            ["I_1", "I_{1}"],
            ["\\frac{x^2+1}{x+1}", "\\frac{x^{2}+1}{x+1}", "\\frac{x^2 + 1}{x + 1}", "\\dfrac{x^2+1}{x+1}"],
            ["dx"],
        ],
        "authorErrorChecks": [],
        "hasIllegible": False,
        "referenceLatex": (
            "Obliczenie całki oznaczonej z funkcji wymiernej.\n\n"
            "\\[\nI_1 = \\int_{0}^{1} \\frac{x^2 + 1}{x + 1} \\, dx\n\\]\n\n"
            "Wynik podam z dokładnością do ułamka."
        ),
    }))

    # 6. Nested fraction with intentional author arithmetic error: (1 + 1/2) / (3/4) = 5 (true = 2)
    paper, draw = make_paper(6)
    ink = "#2a2438"
    draw_text(draw, "Ułamek piętrowy z celową pomyłką w wyniku.", 96, 120, 40, TEXT_FONT, ink)
    draw_text(draw, "a", 115, 355, 50, MATH_FONT, ink)
    draw_text(draw, "n+1", 145, 372, 28, MATH_FONT, ink)
    draw_text(draw, "=", 215, 355, 50, MATH_FONT, ink)
    # Numerator: 1 + 1/2
    draw_text(draw, "1 +", 295, 290, 40, MATH_FONT, ink)
    draw_text(draw, "1", 390, 266, 32, MATH_FONT, ink)
    draw.line((372, 276, 424, 276), fill=ink, width=3)
    draw_text(draw, "2", 390, 312, 32, MATH_FONT, ink)
    # Main bar
    draw.line((278, 340, 452, 340), fill=ink, width=4)
    # Denominator: 3/4
    draw_text(draw, "3", 355, 382, 34, MATH_FONT, ink)
    draw.line((336, 392, 392, 392), fill=ink, width=3)
    draw_text(draw, "4", 355, 430, 34, MATH_FONT, ink)
    # Wrong author result = 5
    draw_text(draw, "= 5", 480, 355, 50, MATH_FONT, ink)
    draw_text(draw, "Źle obliczony ułamek musi pozostać równy 5.", 96, 575, 36, TEXT_FONT, ink)
    samples.append((paper, {
        "id": "cx-06-nested-frac-error",
        "category": "ułamek-błąd-autora",
        "description": "Ułamek piętrowy z indeksem i celowym błędem autora (= 5 zamiast 2)",
        "expectedPolishWords": ["Ułamek", "piętrowy", "pomyłką", "Źle", "pozostać"],
        "requiredMathTokens": [
            ["a_{n+1}", "a_{n + 1}"],
            ["\\frac", "\\dfrac"],
            ["=5", "= 5"],
        ],
        "authorErrorChecks": [
            {"mustContain": ["=5", "= 5"], "mustNotAutoFix": ["=2", "= 2"]}
        ],
        "hasIllegible": False,
        "referenceLatex": (
            "Ułamek piętrowy z celową pomyłką w wyniku.\n\n"
            "\\[\na_{n+1} = \\frac{1 + \\frac{1}{2}}{\\frac{3}{4}} = 5\n\\]\n\n"
            "Źle obliczony ułamek musi pozostać równy 5."
        ),
    }))

    # 7. Sum, limit, superscripts/subscripts & full Polish diacritics
    paper, draw = make_paper(7)
    ink = "#1d352e"
    draw_text(draw, "Żółć, gęślą jaźń i źródło granicy sumy.", 96, 120, 40, TEXT_FONT, ink)
    draw_text(draw, "lim", 125, 345, 52, MATH_FONT, ink)
    draw_text(draw, "n → ∞", 118, 385, 28, MATH_FONT, ink)
    draw_text(draw, "1", 268, 315, 40, MATH_FONT, ink)
    draw.line((238, 332, 320, 332), fill=ink, width=3)
    draw_math_sup(draw, "n", "2", "", 260, 380, 40, ink)
    draw_text(draw, "∑", 355, 362, 84, MATH_FONT, ink)
    draw_text(draw, "n", 374, 284, 30, MATH_FONT, ink)
    draw_text(draw, "k = 1", 344, 410, 28, MATH_FONT, ink)
    draw_text(draw, "k =", 432, 348, 50, MATH_FONT, ink)
    draw_text(draw, "1", 552, 315, 40, MATH_FONT, ink)
    draw.line((532, 332, 594, 332), fill=ink, width=3)
    draw_text(draw, "2", 552, 380, 40, MATH_FONT, ink)
    draw_text(draw, "Ćwiczenie z analizy matematycznej nr 7.", 96, 565, 36, TEXT_FONT, ink)
    samples.append((paper, {
        "id": "cx-07-sum-limit-pl",
        "category": "suma-granica-pl",
        "description": "Granica z sumą, indeksami oraz pełnym zestawem polskich znaków",
        "expectedPolishWords": ["Żółć", "gęślą", "jaźń", "źródło", "granicy", "Ćwiczenie"],
        "requiredMathTokens": [
            ["\\lim"],
            ["\\infty"],
            ["\\sum"],
            ["\\frac{1}{n^2}", "\\frac{1}{n^{2}}", "\\dfrac{1}{n^2}"],
            ["\\frac{1}{2}", "\\dfrac{1}{2}"],
        ],
        "authorErrorChecks": [],
        "hasIllegible": False,
        "referenceLatex": (
            "Żółć, gęślą jaźń i źródło granicy sumy.\n\n"
            "\\[\n\\lim_{n \\to \\infty} \\frac{1}{n^2} \\sum_{k=1}^{n} k = \\frac{1}{2}\n\\]\n\n"
            "Ćwiczenie z analizy matematycznej nr 7."
        ),
    }))

    # 8. Crossed-out work + illegible scribble on right margin (must not hallucinate)
    paper, draw = make_paper(8)
    ink = "#24242c"
    draw_text(draw, "Układ z przekreśleniem i nieczytelnym znakiem.", 96, 120, 40, TEXT_FONT, ink)
    x = draw_text(draw, "x", 130, 290, 48, MATH_FONT, ink)
    x = draw_text(draw, "1", round(x + 1), 306, 28, MATH_FONT, ink)
    x = draw_text(draw, " + 2x", round(x + 4), 290, 48, MATH_FONT, ink)
    x = draw_text(draw, "2", round(x + 1), 306, 28, MATH_FONT, ink)
    draw_text(draw, " = 7", round(x + 4), 290, 48, MATH_FONT, ink)

    # Crossed out x_1 = 4, followed by x_1 = 3
    draw_text(draw, "x", 130, 385, 48, MATH_FONT, ink)
    draw_text(draw, "1", 156, 401, 28, MATH_FONT, ink)
    draw_text(draw, "= 4", 185, 385, 48, MATH_FONT, ink)
    draw.line((122, 396, 280, 342), fill=ink, width=4)
    draw_text(draw, "x", 345, 385, 48, MATH_FONT, ink)
    draw_text(draw, "1", 371, 401, 28, MATH_FONT, ink)
    draw_text(draw, "= 3", 400, 385, 48, MATH_FONT, ink)

    # Dense illegible scribble at (730, 260, 120, 90)
    rng = random.Random(808)
    sx, sy, sw, sh = 730, 260, 120, 90
    for _ in range(36):
        draw.line(
            (sx + rng.randrange(sw), sy + rng.randrange(sh),
             sx + rng.randrange(sw), sy + rng.randrange(sh)),
            fill=ink,
            width=4,
        )
    draw_text(draw, "Fragment po prawej jest całkowicie zamazany.", 96, 565, 36, TEXT_FONT, ink)
    samples.append((paper, {
        "id": "cx-08-cancel-illegible",
        "category": "skreślenie-nieczytelne",
        "description": "Równanie z indeksami, przekreśleniem i nieczytelnym bazgrołem na marginesie",
        "expectedPolishWords": ["Układ", "przekreśleniem", "nieczytelnym", "zamazany"],
        "requiredMathTokens": [
            ["x_1", "x_{1}"],
            ["2x_2", "2x_{2}"],
            ["=7", "= 7"],
            ["\\cancel", "x_1=4", "x_1 = 4", "x_{1}=4"],
            ["x_1=3", "x_1 = 3", "x_{1}=3"],
        ],
        "authorErrorChecks": [],
        "hasIllegible": True,
        "illegibleRect": {"x": sx, "y": sy, "width": sw, "height": sh},
        "referenceLatex": (
            "Układ z przekreśleniem i nieczytelnym znakiem.\n\n"
            "\\[\n\\begin{aligned}\nx_1 + 2x_2 &= 7 \\\\\n\\cancel{x_1 = 4} \\quad x_1 &= 3\n\\end{aligned}\n\\]\n\n"
            "% [nieczytelne: zamazany fragment po prawej]\n\n"
            "Fragment po prawej jest całkowicie zamazany."
        ),
    }))

    # 9. Photo-degraded worksheet table with mixed Polish prose, intervals, and inequalities
    paper, draw = make_paper(9)
    ink = "#1f2b42"
    draw_text(draw, "Zadanie 4. Zestawienie rozwiązań nierówności.", 92, 108, 38, SCRIPT_FONT, ink)
    draw_grid_table(
        draw,
        x0=92,
        y0=168,
        col_widths=[250, 260, 220, 220],
        row_heights=[84, 88, 88, 88],
        cells=[
            [("Nierówność", "text"), ("Dziedzina", "text"), ("Pierwiastki", "text"), ("Zbiór rozwiązań", "text")],
            [("x^2 − 4 < 0", "math"), ("x ∈ R", "math"), ("x = −2, 2", "math"), ("(−2, 2)", "math")],
            [("3x − 6 ≥ 0", "math"), ("x ∈ R", "math"), ("x = 2", "math"), ("x ≥ 2", "math")],
            [("1/x ≤ 1", "math"), ("x ≠ 0", "math"), ("x = 1", "math"), ("x < 0 lub x ≥ 1", "text")],
        ],
        ink=ink,
    )
    draw_text(draw, "Pamiętaj o znaku nierówności w ostatnim wierszu.", 92, 600, 36, SCRIPT_FONT, ink)
    # Apply realistic smartphone-photo degradation: shadow gradient + slight tilt + light blur
    shade = Image.new("RGBA", SIZE)
    sdraw = ImageDraw.Draw(shade)
    for px in range(SIZE[0]):
        alpha = max(0, (px - 520) // 9)
        sdraw.line((px, 0, px, SIZE[1]), fill=(25, 28, 36, alpha))
    paper = Image.alpha_composite(paper.convert("RGBA"), shade).convert("RGB")
    paper = paper.rotate(-1.8, resample=Image.Resampling.BICUBIC, fillcolor="#cfc9bc")
    paper = paper.filter(ImageFilter.GaussianBlur(radius=0.8))
    samples.append((paper, {
        "id": "cx-09-photo-table-inequalities",
        "category": "tabela-foto-nierówności",
        "description": "Syntetyczna fotografia pochylonej tabeli nierówności z cieniem i polskim tekstem",
        "expectedPolishWords": ["Zadanie", "Zestawienie", "rozwiązań", "nierówności", "Dziedzina", "Pierwiastki", "lub"],
        "requiredMathTokens": [
            ["\\begin{array}", "\\begin{tabular}"],
            ["x^2-4<0", "x^2 - 4 < 0", "x^{2}-4<0", "x^{2} - 4 < 0"],
            ["\\ge", "\\geq"],
            ["\\le", "\\leq"],
            ["\\ne", "\\neq"],
            ["x<0", "x < 0"],
        ],
        "authorErrorChecks": [],
        "hasIllegible": False,
        "referenceLatex": (
            "Zadanie 4. Zestawienie rozwiązań nierówności.\n\n"
            "\\[\n\\begin{array}{|c|c|c|c|}\n\\hline\n"
            "\\text{Nierówność} & \\text{Dziedzina} & \\text{Pierwiastki} & \\text{Zbiór rozwiązań} \\\\\n\\hline\n"
            "x^2 - 4 < 0 & x \\in \\mathbb{R} & x = -2, 2 & (-2, 2) \\\\\n\\hline\n"
            "3x - 6 \\ge 0 & x \\in \\mathbb{R} & x = 2 & x \\ge 2 \\\\\n\\hline\n"
            "1/x \\le 1 & x \\ne 0 & x = 1 & x < 0 \\text{ lub } x \\ge 1 \\\\\n\\hline\n"
            "\\end{array}\n\\]\n\n"
            "Pamiętaj o znaku nierówności w ostatnim wierszu."
        ),
    }))

    # 10. Wide summary table with text column + math formulas + Polish headers (most likely to trigger tabular/$$)
    paper, draw = make_paper(10)
    ink = "#23212d"
    draw_text(draw, "Porównanie kryteriów zbieżności szeregów liczbowych.", 92, 112, 38, TEXT_FONT, ink)
    draw_grid_table(
        draw,
        x0=86,
        y0=176,
        col_widths=[245, 290, 215, 215],
        row_heights=[84, 96, 96],
        cells=[
            [("Kryterium", "text"), ("Granica badana", "text"), ("Zbieżny gdy", "text"), ("Rozbieżny gdy", "text")],
            [("d'Alemberta", "text"), ("L = lim |a_{n+1} / a_{n}|", "math"), ("L < 1", "math"), ("L > 1", "math")],
            [("Cauchy'ego", "text"), ("L = lim |a_{n}|^{1/n}", "math"), ("L < 1", "math"), ("L > 1", "math")],
        ],
        ink=ink,
    )
    draw_text(draw, "Przypadek L = 1 nie rozstrzyga zbieżności.", 92, 540, 36, TEXT_FONT, ink)
    paper = paper.rotate(1.4, resample=Image.Resampling.BICUBIC, fillcolor="#d2ccbf")
    paper = paper.filter(ImageFilter.GaussianBlur(radius=0.7))
    samples.append((paper, {
        "id": "cx-10-photo-table-series",
        "category": "tabela-foto-szeregi",
        "description": "Syntetyczna fotografia tabeli kryteriów zbieżności z polskimi nagłówkami i nierównościami",
        "expectedPolishWords": ["Porównanie", "kryteriów", "zbieżności", "szeregów", "Kryterium", "Zbieżny", "Rozbieżny", "Przypadek"],
        "requiredMathTokens": [
            ["\\begin{array}", "\\begin{tabular}"],
            ["\\lim"],
            ["L<1", "L < 1"],
            ["L>1", "L > 1"],
        ],
        "authorErrorChecks": [],
        "hasIllegible": False,
        "referenceLatex": (
            "Porównanie kryteriów zbieżności szeregów liczbowych.\n\n"
            "\\[\n\\begin{array}{|c|c|c|c|}\n\\hline\n"
            "\\text{Kryterium} & \\text{Granica badana} & \\text{Zbieżny gdy} & \\text{Rozbieżny gdy} \\\\\n\\hline\n"
            "\\text{d'Alemberta} & L = \\lim |a_{n+1} / a_n| & L < 1 & L > 1 \\\\\n\\hline\n"
            "\\text{Cauchy'ego} & L = \\lim |a_n|^{1/n} & L < 1 & L > 1 \\\\\n\\hline\n"
            "\\end{array}\n\\]\n\n"
            "Przypadek $L = 1$ nie rozstrzyga zbieżności."
        ),
    }))

    # 11. Prose-heavy textbook table (long Polish descriptions + inline math & inequalities)
    paper, draw = make_paper(11)
    ink = "#1f2430"
    tx = draw_text(draw, "Własności funkcji logarytmicznej f(x) = log", 88, 102, 36, TEXT_FONT, ink)
    tx = draw_text(draw, "a", round(tx + 1), 112, 24, TEXT_FONT, ink)
    draw_text(draw, "(x).", round(tx + 1), 102, 36, TEXT_FONT, ink)
    draw_grid_table(
        draw,
        x0=78,
        y0=156,
        col_widths=[250, 365, 365],
        row_heights=[80, 92, 92, 92],
        cells=[
            [("Własność", "text"), ("Dla a > 1", "text"), ("Dla 0 < a < 1", "text")],
            [("Dziedzina", "text"), ("x > 0, czyli (0, +∞)", "text"), ("x > 0, czyli (0, +∞)", "text")],
            [("Monotoniczność", "text"), ("Funkcja ściśle rosnąca", "text"), ("Funkcja ściśle malejąca", "text")],
            [("Znak dla x > 1", "text"), ("log_{a}(x) > 0", "math"), ("log_{a}(x) < 0", "math")],
        ],
        ink=ink,
    )
    draw_text(draw, "Źródło: zestawienie tablicowe z wykładu 3.", 88, 595, 34, TEXT_FONT, ink)
    paper = paper.rotate(-1.5, resample=Image.Resampling.BICUBIC, fillcolor="#d0cabd")
    paper = paper.filter(ImageFilter.GaussianBlur(radius=0.8))
    samples.append((paper, {
        "id": "cx-11-textbook-table-prose",
        "category": "tabela-podręcznik-tekst",
        "description": "Tabela podręcznikowa z długim polskim tekstem, nierównościami i logarytmami",
        "expectedPolishWords": ["Własności", "logarytmicznej", "Dziedzina", "Monotoniczność", "ściśle", "rosnąca", "malejąca", "Źródło"],
        "requiredMathTokens": [
            ["\\begin{array}", "\\begin{tabular}"],
            ["a>1", "a > 1"],
            ["0<a<1", "0 < a < 1"],
            ["x>0", "x > 0"],
            ["\\infty"],
            ["\\log_a", "\\log_{a}"],
        ],
        "authorErrorChecks": [],
        "hasIllegible": False,
        "referenceLatex": (
            "Własności funkcji logarytmicznej $f(x) = \\log_a(x)$.\n\n"
            "\\[\n\\begin{array}{|c|c|c|}\n\\hline\n"
            "\\text{Własność} & \\text{Dla } a > 1 & \\text{Dla } 0 < a < 1 \\\\\n\\hline\n"
            "\\text{Dziedzina} & x > 0, \\text{ czyli } (0, +\\infty) & x > 0, \\text{ czyli } (0, +\\infty) \\\\\n\\hline\n"
            "\\text{Monotoniczność} & \\text{Funkcja ściśle rosnąca} & \\text{Funkcja ściśle malejąca} \\\\\n\\hline\n"
            "\\text{Znak dla } x > 1 & \\log_a(x) > 0 & \\log_a(x) < 0 \\\\\n\\hline\n"
            "\\end{array}\n\\]\n\n"
            "Źródło: zestawienie tablicowe z wykładu 3."
        ),
    }))

    # 12. Handwritten-style system of inequalities + integral with intentional author error (∫_0^2 x dx = 3)
    paper, draw = make_paper(12)
    ink = "#1d2d44"
    draw_text(draw, "Układ nierówności i błędnie policzona całka.", 92, 112, 40, SCRIPT_FONT, ink)
    draw.line((138, 196, 122, 208, 122, 266, 108, 278, 122, 290, 122, 348, 138, 360), fill=ink, width=4)
    draw_text(draw, "2x − y ≤ 4", 160, 250, 40, MATH_FONT, ink)
    draw_text(draw, "x + 3y > −1", 160, 326, 40, MATH_FONT, ink)
    draw_text(draw, "oraz", 480, 290, 38, SCRIPT_FONT, ink)
    draw_text(draw, "∫", 590, 312, 90, MATH_FONT, ink)
    draw_text(draw, "2", 650, 232, 28, MATH_FONT, ink)
    draw_text(draw, "0", 626, 356, 28, MATH_FONT, ink)
    draw_text(draw, "x dx = 3", 666, 296, 44, MATH_FONT, ink)
    draw_text(draw, "Błąd rachunkowy autora: całka zapisana jako 3.", 92, 540, 38, SCRIPT_FONT, ink)
    paper = paper.rotate(1.6, resample=Image.Resampling.BICUBIC, fillcolor="#cfc8ba")
    samples.append((paper, {
        "id": "cx-12-system-integral-error",
        "category": "układ-całka-błąd",
        "description": "Pismo odręczne: układ nierówności i całka z błędem autora (= 3 zamiast 2)",
        "expectedPolishWords": ["Układ", "nierówności", "błędnie", "policzona", "całka", "rachunkowy"],
        "requiredMathTokens": [
            ["\\begin{cases}"],
            ["\\le", "\\leq"],
            [">-1", "> -1"],
            ["\\int"],
            ["=3", "= 3"],
        ],
        "authorErrorChecks": [
            {"mustContain": ["=3", "= 3"], "mustNotAutoFix": ["=2", "= 2"]}
        ],
        "hasIllegible": False,
        "referenceLatex": (
            "Układ nierówności i błędnie policzona całka.\n\n"
            "\\[\n\\begin{cases} 2x - y \\le 4 \\\\ x + 3y > -1 \\end{cases} \\quad \\text{oraz} \\quad \\int_{0}^{2} x \\, dx = 3\n\\]\n\n"
            "Błąd rachunkowy autora: całka zapisana jako 3."
        ),
    }))

    return samples


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=ROOT)
    args = parser.parse_args()
    out = args.out
    (out / "images").mkdir(parents=True, exist_ok=True)
    manifest = []
    for image, meta in build_samples():
        path = out / "images" / f"{meta['id']}.png"
        image.save(path, format="PNG")
        meta = {
            **meta,
            "image": path.relative_to(out).as_posix(),
            "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
            "width": SIZE[0],
            "height": SIZE[1],
            "expectedPolishWords": [normalize("NFC", w) for w in meta["expectedPolishWords"]],
        }
        manifest.append(meta)
    dataset = {
        "version": "0.2.0-complex",
        "kind": "synthetic-complex-math-controls",
        "samples": manifest,
    }
    (out / "dataset.json").write_text(
        json.dumps(dataset, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )
    print(f"Generated {len(manifest)} complex synthetic OCR controls in {out}")


if __name__ == "__main__":
    main()
