#!/usr/bin/env python3
"""Generate chess piece PNG images using Unicode chess symbols."""

from PIL import Image, ImageDraw, ImageFont
import os

SIZE = 80
FONT_SIZE = 68

# Unicode chess piece characters (filled/solid variants for both colors)
# Using the "black" (filled) versions for both, colored differently
PIECES = {
    'wK': '\u265A',  # black king glyph, will be colored white
    'wQ': '\u265B',
    'wR': '\u265C',
    'wB': '\u265D',
    'wN': '\u265E',
    'wP': '\u265F',
    'bK': '\u265A',
    'bQ': '\u265B',
    'bR': '\u265C',
    'bB': '\u265D',
    'bN': '\u265E',
    'bP': '\u265F',
}

WHITE_FILL = (240, 240, 240, 255)
WHITE_OUTLINE = (30, 30, 30, 255)
BLACK_FILL = (30, 30, 30, 255)
BLACK_OUTLINE = (200, 200, 200, 255)

FONT_PATH = '/System/Library/Fonts/Apple Symbols.ttf'

def make_piece(char, fill_color, outline_color, path):
    font = ImageFont.truetype(FONT_PATH, FONT_SIZE)

    # Render with outline by drawing the character multiple times offset
    img = Image.new('RGBA', (SIZE, SIZE), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)

    # Measure text
    bbox = draw.textbbox((0, 0), char, font=font)
    tw = bbox[2] - bbox[0]
    th = bbox[3] - bbox[1]
    x = (SIZE - tw) // 2 - bbox[0]
    y = (SIZE - th) // 2 - bbox[1]

    # Draw outline (offset in 8 directions)
    for dx in [-2, -1, 0, 1, 2]:
        for dy in [-2, -1, 0, 1, 2]:
            if dx == 0 and dy == 0:
                continue
            draw.text((x + dx, y + dy), char, font=font, fill=outline_color)

    # Draw main fill
    draw.text((x, y), char, font=font, fill=fill_color)

    img.save(path)
    print(f'  Saved {path}')

out_dir = os.path.join(os.path.dirname(__file__), 'assets', 'pieces')
os.makedirs(out_dir, exist_ok=True)

print('Generating chess piece images...')
for name, char in PIECES.items():
    is_white = name.startswith('w')
    fill = WHITE_FILL if is_white else BLACK_FILL
    outline = WHITE_OUTLINE if is_white else BLACK_OUTLINE
    make_piece(char, fill, outline, os.path.join(out_dir, f'{name}.png'))

print('Done.')
