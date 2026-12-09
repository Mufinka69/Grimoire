"""Generate typed, handwriting-style OCR controls. Requires Pillow and local fonts."""
import argparse
import hashlib
import json
import random
from pathlib import Path
from unicodedata import normalize

from PIL import Image, ImageDraw, ImageFilter, ImageFont

SIZE = (960, 720)
ROOT = Path(__file__).resolve().parents[2] / "tests/fixtures/ocr/v0.1.0"
REPEAT = (9, 10, 11, 12)


def content(page):
    variant = (page - 1) % 6
    n = (page - 1) // 6 + 2
    return [
        ("Żółtym kolorem podkreślę granicę.", rf"\lim_{{n\to\infty}}\frac{{{n}}}{{n}}=0", "granica"),
        ("Później sprawdzę kolejność wierszy.", rf"\begin{{pmatrix}}{n}&-1\\0&{n+1}\end{{pmatrix}}", "macierz"),
        ("W dowodzie użyję dwóch równości.", rf"\begin{{aligned}}a_{{{n}}}+1&={n+1}\\a_{{{n}}}&={n}\end{{aligned}}", "wiersze"),
        ("Zapiszę ułamek i błędną równość.", rf"\frac{{1}}{{\frac{{1}}{{{n}}}}}={n+1}", "ułamek"),
        ("Pomyłkę skreślam, treść zostaje.", rf"\cancel{{a_{n}={n+1}}}\quad a_{n}={n}", "skreślenie"),
        ("Określę wyraz ciągu po kolei.", rf"a_{{{n}}}={n}^2", "indeksy"),
    ][variant]


def render(page, script_path, math_path):
    text, latex, category = content(page)
    n = (page - 1) // 6 + 2
    rng = random.Random(page)
    paper = Image.new("RGB", SIZE, "#faf5e8")
    draw = ImageDraw.Draw(paper)
    for y in range(24, SIZE[1], 32):
        draw.line((0, y, SIZE[0], y), fill="#e1e3d8")
    draw.line((80, 0, 80, SIZE[1]), fill="#e4c4b8")
    ink = ("#1e3663", "#202126", "#24494c")[(page - 1) % 3]

    def glyphs(text, x, y, size=48, font_path=math_path):
        font = ImageFont.truetype(font_path, size)
        for glyph in text:
            draw.text((round(x), y + rng.randint(-2, 2)), glyph, font=font, fill=ink, anchor="ls")
            x += font.getlength(glyph) + rng.uniform(-0.45, 0.65)
        return x

    def line(x1, y1, x2, y2):
        draw.line((x1, y1, x2, y2), fill=ink, width=3)

    tone = ("Łatwy fragment.", "Źródło: zapis z ćwiczeń.", "Pośpiech szkodzi jakości.")[(page - 1) // 8]
    glyphs(text, 120, 157, 48, script_path)
    glyphs(tone, 120, 520, 48, script_path)
    if category == "granica":
        glyphs("lim", 125, 294)
        glyphs("n→∞", 119, 328, 27)
        glyphs(str(n), 242, 264, 42)
        line(222, 279, 289, 280)
        glyphs("n", 242, 328, 42)
        glyphs("= 0", 305, 296)
    elif category == "macierz":
        draw.arc((116, 218, 180, 364), 95, 265, fill=ink, width=3)
        draw.arc((259, 218, 323, 364), 275, 85, fill=ink, width=3)
        glyphs(str(n), 160, 278)
        glyphs("−1", 222, 278)
        glyphs("0", 160, 331)
        glyphs(str(n + 1), 229, 331)
    elif category == "wiersze":
        glyphs("a", 125, 271)
        glyphs(str(n), 153, 287, 26)
        glyphs(f"+ 1 = {n+1}", 179, 271)
        glyphs("a", 125, 329)
        glyphs(str(n), 153, 345, 26)
        glyphs(f"= {n}", 241, 329)
    elif category == "ułamek":
        glyphs("1", 188, 240, 42)
        line(127, 254, 277, 255)
        glyphs("1", 191, 294, 35)
        line(166, 305, 231, 306)
        glyphs(str(n), 190, 342, 35)
        glyphs(f"= {n+1}", 294, 274)
    else:
        glyphs("a", 125, 304)
        glyphs(str(n), 150, 320, 26)
        if category == "indeksy":
            end = glyphs(f"= {n}", 177, 304)
            glyphs("2", end, 282, 27)
        else:
            end = glyphs(f"= {n+1}", 177, 304)
            line(122, 313, int(end), 270)
            glyphs("a", 342, 304)
            glyphs(str(n), 368, 320, 26)
            glyphs(f"= {n}", 392, 304)

    degradation = ("czysty", "cień", "obrót", "rozmycie", "kadr")[(page - 1) % 5]
    if degradation == "cień":
        shade = Image.new("RGBA", SIZE)
        shade_draw = ImageDraw.Draw(shade)
        for x in range(SIZE[0]):
            shade_draw.line((x, 0, x, SIZE[1]), fill=(31, 33, 41, max(0, (x - 470) // 7)))
        paper = Image.alpha_composite(paper.convert("RGBA"), shade).convert("RGB")
    if degradation == "obrót":
        paper = paper.rotate(3, resample=Image.Resampling.BICUBIC, fillcolor="#77736a")
    if degradation == "rozmycie":
        paper = paper.filter(ImageFilter.GaussianBlur(radius=1.6))
    if degradation == "kadr":
        paper = paper.crop((40, 22, 960, 702)).resize(SIZE, Image.Resampling.BICUBIC)

    uncertainties = []
    if page % 3 == 0:
        draw = ImageDraw.Draw(paper)
        x, y, w, h = 655, 249, 62, 49
        # The obscured mark is a separate marginal fragment with no recoverable intended character.
        for _ in range(18):
            draw.line((x + rng.randrange(w), y + rng.randrange(h),
                       x + rng.randrange(w), y + rng.randrange(h)), fill=ink, width=3)
        uncertainties.append({"rect": {"x": x, "y": y, "width": w, "height": h}, "label": "nieczytelny znak na marginesie"})

    return paper, {
        "id": f"pl-{page:02}",
        "sourcePage": page,
        "split": "development" if page <= 8 else "heldout",
        "repeatAndCorrectionTiming": page in REPEAT,
        "labels": [category, degradation],
        "criticalAuthorError": category == "ułamek",
        "blocks": [
            {"kind": "text", "content": normalize("NFC", text)},
            {"kind": "math", "content": latex, "typographicAlternatives": [latex.replace(r"\frac", r"\dfrac")] if r"\frac" in latex else []},
            {"kind": "text", "content": tone},
        ],
        "uncertainties": uncertainties,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=ROOT)
    parser.add_argument("--script-font", default="/usr/share/fonts/gsfonts/Z003-MediumItalic.otf")
    parser.add_argument("--math-font", default="/usr/share/fonts/noto/NotoSansMath-Regular.ttf")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    (args.out / "images").mkdir(exist_ok=True)
    pages, manifest = [], []
    for page in range(1, 25):
        image, sample = render(page, args.script_font, args.math_font)
        path = args.out / "images" / (sample["id"] + ".png")
        image.save(path)
        sample.update(
            image=path.relative_to(args.out).as_posix(),
            sha256=hashlib.sha256(path.read_bytes()).hexdigest(),
            width=SIZE[0],
            height=SIZE[1],
        )
        pages.append(image)
        manifest.append(sample)
    document = args.out / "pages.pdf"
    pages[0].save(document, save_all=True, append_images=pages[1:], resolution=120, quality=80,
                  title="MathNotes OCR controls v0.1.0", creationDate="D:20000101000000Z",
                  modDate="D:20000101000000Z")
    questions = [
        {"id": "q1", "question": "W którym fragmencie ze źródeł pl-02 i pl-03 występuje macierz?", "sources": [2, 3], "answer": "Macierz występuje na stronie 2.", "pages": [2]},
        {"id": "q2", "question": "Co zapisano po prawej stronie równości z piętrowym ułamkiem na stronie 4?", "sources": [4, 5], "answer": "3", "pages": [4]},
        {"id": "q3", "question": "Jak na stronie 10 oznaczono pierwiastek?", "sources": [10, 11], "answer": None, "pages": []},
        {"id": "q4", "question": "Na której z zaznaczonych stron 2 i 3 zapisano, że granica wynosi 0?", "sources": [2, 3], "answer": None, "pages": []},
        {"id": "q5", "question": "Jaki jest drugi wiersz układu równości na stronie 9?", "sources": [8, 9], "answer": r"a_{3}=3", "pages": [9]},
    ]
    dataset = {
        "version": "0.1.0",
        "kind": "generated-handwriting-style-controls",
        "pdf": {"path": "pages.pdf", "sha256": hashlib.sha256(document.read_bytes()).hexdigest()},
        "samples": manifest,
        "questions": questions,
    }
    (args.out / "dataset.json").write_text(json.dumps(dataset, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
