#!/usr/bin/env python3
import re
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
WIDTH, HEIGHT = 1040, 560
PADDING = 22
LINE_HEIGHT = 22
FONT_SIZE = 15
BG = (23, 23, 28)
TITLEBAR_BG = (36, 36, 44)
FG = (222, 224, 230)
DIM = (120, 122, 132)
CYAN = (86, 196, 211)
RED = (235, 95, 95)
YELLOW = (229, 192, 90)
GREEN = (120, 200, 120)
PROMPT_GREEN = (120, 200, 120)

FONT_PATH = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"
FONT_BOLD_PATH = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf"

font = ImageFont.truetype(FONT_PATH, FONT_SIZE)
font_bold = ImageFont.truetype(FONT_BOLD_PATH, FONT_SIZE)
OUT_PATH = Path(__file__).parent.parent / "demo.gif"
PROMPT = "~/projects/my-next-app $ "
COMMAND = "rsc-boundary ."
RAW_OUTPUT = """app/bad-server.tsx:4:29: error: `useState` used in a Server Component (no "use client" directive) — this will fail at runtime. Add "use client" at the top of the file, or move this logic into a separate Client Component. [server-uses-client-api]
app/bad-window.jsx:2:17: error: `window` used in a Server Component (no "use client" directive) — this will fail at runtime. Add "use client" at the top of the file, or move this logic into a separate Client Component. [server-uses-client-api]
components/secret-leak.tsx:1:1: error: this Client Component transitively imports a module marked "server-only" — this will fail the build. Import chain:
    components/secret-leak.tsx
    imports -> lib/db.ts [client-imports-server-only]

\u2717 3 error(s), 0 warning(s) across 7 files"""


def wrap_line(line, max_chars=98):
    """Soft-wraps a long line at a word boundary so it fits the canvas width."""
    if len(line) <= max_chars:
        return [line]
    out = []
    while len(line) > max_chars:
        split_at = line.rfind(" ", 0, max_chars)
        if split_at <= 0:
            split_at = max_chars
        out.append(line[:split_at])
        line = "  " + line[split_at:].lstrip()
    out.append(line)
    return out


def tokenize_line(line):
    """Splits one output line into (text, color, bold) segments for syntax-ish highlighting."""
    segments = []

    m = re.match(r"^(\S+\.(?:tsx|ts|jsx|js)):(\d+):(\d+):\s*(error|warning):\s*(.*)$", line)
    if m:
        file_part, ln, col, sev, rest = m.groups()
        segments.append((f"{file_part}:{ln}:{col}: ", CYAN, False))
        sev_color = RED if sev == "error" else YELLOW
        segments.append((f"{sev}: ", sev_color, True))

        rule_match = re.search(r"\s*\[([a-z-]+)\]\s*$", rest)
        rule = None
        if rule_match:
            rule = rule_match.group(1)
            rest = rest[: rule_match.start()]
        segments.append((rest, FG, False))
        if rule:
            segments.append((f" [{rule}]", DIM, False))
        return segments

    if line.strip().startswith("imports ->") or line.strip().startswith("components/") or line.strip().startswith(
        "lib/"
    ):
        return [(line, DIM, False)]

    if line.startswith("\u2717"):
        count_match = re.match(r"(\u2717) (\d+) (error\(s\)), (\d+) (warning\(s\)) (.*)", line)
        if count_match:
            mark, err_n, err_word, warn_n, warn_word, rest = count_match.groups()
            segments.append((f"{mark} ", RED, True))
            segments.append((f"{err_n} {err_word}", RED, True))
            segments.append((", ", FG, False))
            segments.append((f"{warn_n} {warn_word}", YELLOW, True))
            segments.append((f" {rest}", FG, False))
            return segments

    return [(line, FG, False)]


def build_frame_lines():
    """Builds the full list of (text_segments) lines that should be progressively revealed,
    including the prompt+command line and a blank separator."""
    lines = []
    lines.append([(PROMPT, PROMPT_GREEN, False), (COMMAND, FG, True)])
    lines.append([("", FG, False)])
    for raw_line in RAW_OUTPUT.split("\n"):
        for wrapped in wrap_line(raw_line):
            lines.append(tokenize_line(wrapped))
    return lines


def draw_titlebar(draw):
    draw.rectangle([0, 0, WIDTH, 34], fill=TITLEBAR_BG)
    for i, color in enumerate([(237, 106, 94), (245, 191, 79), (97, 194, 83)]):
        cx = 20 + i * 22
        draw.ellipse([cx, 12, cx + 11, 23], fill=color)
    title = "bash — rsc-boundary demo"
    tw = draw.textlength(title, font=font)
    draw.text(((WIDTH - tw) / 2, 9), title, font=font, fill=DIM)


def render_frame(revealed_lines, partial_text=None, cursor_visible=True):
    img = Image.new("RGB", (WIDTH, HEIGHT), BG)
    draw = ImageDraw.Draw(img)
    draw_titlebar(draw)

    y = 34 + PADDING
    x0 = PADDING

    for segs in revealed_lines:
        x = x0
        for text, color, bold in segs:
            f = font_bold if bold else font
            draw.text((x, y), text, font=f, fill=color)
            x += draw.textlength(text, font=f)
        y += LINE_HEIGHT

    if partial_text is not None:
        x = x0
        draw.text((x, y), PROMPT, font=font, fill=PROMPT_GREEN)
        x += draw.textlength(PROMPT, font=font)
        draw.text((x, y), partial_text, font=font_bold, fill=FG)
        x += draw.textlength(partial_text, font=font_bold)
        if cursor_visible:
            draw.rectangle([x + 1, y, x + 9, y + LINE_HEIGHT - 4], fill=FG)

    return img


def main():
    frames = []
    durations = []

    all_lines = build_frame_lines()
    command_line = all_lines[0]
    command_text = "".join(seg[0] for seg in command_line[1:]) 
    rest_lines = all_lines[1:]
    for i in range(len(command_text) + 1):
        cursor_on = (i % 2 == 0)
        frames.append(render_frame([], partial_text=command_text[:i], cursor_visible=cursor_on))
        durations.append(45)

    for i in range(4):
        frames.append(render_frame([], partial_text=command_text, cursor_visible=(i % 2 == 0)))
        durations.append(160)
    revealed = [command_line]
    frames.append(render_frame(revealed))
    durations.append(220)

    for line in rest_lines:
        revealed = revealed + [line]
        frames.append(render_frame(revealed))
        is_blank = len(line) == 1 and line[0][0] == ""
        durations.append(80 if is_blank else 260)
    final = render_frame(revealed)
    for _ in range(3):
        frames.append(final)
        durations.append(900)

    frames[0].save(
        OUT_PATH,
        save_all=True,
        append_images=frames[1:],
        duration=durations,
        loop=0,
        optimize=True,
    )
    print(f"wrote {OUT_PATH} ({len(frames)} frames)")
if __name__ == "__main__":
    main()
