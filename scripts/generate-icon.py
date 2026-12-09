from PIL import Image, ImageDraw, ImageFilter
import math, os

S = 1024
icon = Image.new("RGBA", (S, S), (0, 0, 0, 0))

# Soft outer shadow
shadow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
sd = ImageDraw.Draw(shadow)
sd.rounded_rectangle((82, 102, 942, 962), radius=210, fill=(0, 0, 0, 150))
shadow = shadow.filter(ImageFilter.GaussianBlur(42))
icon.alpha_composite(shadow)

# Squircle-ish macOS body (rounded rect)
body = Image.new("RGBA", (S, S), (0, 0, 0, 0))
bd = ImageDraw.Draw(body)
# vertical gradient
for y in range(102, 943):
    t = (y - 102) / 840
    r = int(18 + 18 * (1 - t))
    g = int(20 + 16 * (1 - t))
    b = int(30 + 34 * (1 - t))
    bd.line((92, y, 932, y), fill=(r, g, b, 255))
mask = Image.new("L", (S, S), 0)
md = ImageDraw.Draw(mask)
md.rounded_rectangle((92, 92, 932, 932), radius=218, fill=255)
body.putalpha(mask)
icon.alpha_composite(body)

# Inner highlight rim
rim = Image.new("RGBA", (S, S), (0, 0, 0, 0))
rd = ImageDraw.Draw(rim)
rd.rounded_rectangle((99, 99, 925, 925), radius=212, outline=(255, 255, 255, 56), width=3)
icon.alpha_composite(rim)

# Ambient glows
glow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
gd = ImageDraw.Draw(glow)
gd.ellipse((112, 80, 610, 578), fill=(74, 132, 255, 58))
gd.ellipse((410, 430, 940, 940), fill=(176, 86, 255, 46))
gd.ellipse((470, 90, 980, 600), fill=(255, 92, 104, 26))
glow = glow.filter(ImageFilter.GaussianBlur(120))
glow.putalpha(Image.composite(glow.getchannel("A"), Image.new("L", (S,S), 0), mask))
icon.alpha_composite(glow)

# Chrome-inspired orbital ring
ring = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(ring)
cx, cy, r = 512, 512, 258
# base soft ring
d.ellipse((cx-r-18, cy-r-18, cx+r+18, cy+r+18), fill=(255,255,255,16))
d.ellipse((cx-r+14, cy-r+14, cx+r-14, cy+r-14), fill=(0,0,0,0))
# colored arcs with rotation
colors = [(66,133,244,255),(52,168,83,255),(251,188,5,255),(234,67,53,255)]
start = -90
for i, color in enumerate(colors):
    a0 = start + i * 90
    a1 = a0 + 74
    d.arc((cx-r, cy-r, cx+r, cy+r), a0, a1, fill=color, width=46)
# inner dark dome
d.ellipse((cx-152, cy-152, cx+152, cy+152), fill=(12, 15, 25, 245))
d.ellipse((cx-152, cy-152, cx+152, cy+152), outline=(255,255,255,45), width=3)
# highlights on ring
arc_hi = Image.new("RGBA", (S, S), (0,0,0,0))
ad = ImageDraw.Draw(arc_hi)
ad.arc((cx-r+12, cy-r+12, cx+r-12, cy+r-12), 196, 252, fill=(255,255,255,120), width=10)
ad.arc((cx-r+12, cy-r+12, cx+r-12, cy+r-12), 18, 50, fill=(255,255,255,90), width=8)
ring.alpha_composite(arc_hi)
icon.alpha_composite(ring)

# Center glyph: minimalist C
glyph = Image.new("RGBA", (S, S), (0, 0, 0, 0))
gd = ImageDraw.Draw(glyph)
gd.arc((405, 405, 619, 619), 40, 320, fill=(250, 251, 255, 255), width=46)
# rounded end caps
for ang in (40, 320):
    rad = math.radians(ang)
    x = 512 + 107 * math.cos(rad)
    y = 512 + 107 * math.sin(rad)
    gd.ellipse((x-23, y-23, x+23, y+23), fill=(250,251,255,255))
# small warm dot accent
gd.ellipse((610, 380, 654, 424), fill=(255, 117, 92, 255))
icon.alpha_composite(glyph)

# subtle top sheen
sheen = Image.new("RGBA", (S, S), (0,0,0,0))
sh = ImageDraw.Draw(sheen)
sh.ellipse((120, -150, 900, 450), fill=(255,255,255,28))
sheen = sheen.filter(ImageFilter.GaussianBlur(60))
sheen.putalpha(Image.composite(sheen.getchannel("A"), Image.new("L", (S,S), 0), mask))
icon.alpha_composite(sheen)

os.makedirs("src-tauri/icons", exist_ok=True)
os.makedirs("public", exist_ok=True)
icon.save("src-tauri/icons/icon.png")
icon.save("public/chromify-icon.png")

# Standard Tauri PNG sizes
for size in (32, 128, 256, 512):
    icon.resize((size, size), Image.LANCZOS).save(f"src-tauri/icons/{size}x{size}.png")
icon.resize((256,256), Image.LANCZOS).save("src-tauri/icons/128x128@2x.png")

# macOS .icns via iconset
iconset = "src-tauri/icons/Chromify.iconset"
os.makedirs(iconset, exist_ok=True)
for base in (16, 32, 128, 256, 512):
    icon.resize((base, base), Image.LANCZOS).save(f"{iconset}/icon_{base}x{base}.png")
    icon.resize((base*2, base*2), Image.LANCZOS).save(f"{iconset}/icon_{base}x{base}@2x.png")
os.system(f"iconutil -c icns '{iconset}' -o src-tauri/icons/icon.icns")
print("icons generated")
