"""Põe o ícone e os dados de versão no mywin.exe já compilado (só Windows, sem dependências além do Pillow).

Uso: python recursos/icone.py caminho/do/mywin.exe 0.1.0
"""
import ctypes, io, struct, sys
from ctypes import wintypes
from PIL import Image

exe, versao = sys.argv[1], sys.argv[2]

# Desenho 16x16: a janelinha do MyWin nas cores do tema Sertão
base = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
cores = [(0xFC, 0xB4, 0x5C), (0xFD, 0xCC, 0x8E), (0xCA, 0x7B, 0x65), (0xA3, 0x59, 0x8D)]
for y in range(16):
    for x in range(16):
        if x in (0, 15) and y in (0, 15):
            continue
        base.putpixel((x, y), (0x2A, 0x12, 0x38, 255))
        if 3 <= x < 13 and 3 <= y < 13 and x not in (7, 8) and y not in (7, 8):
            base.putpixel((x, y), cores[(y > 8) * 2 + (x > 8)] + (255,))

imagens = []
for t in (16, 32, 48, 64, 256):
    im = base.resize((t, t), Image.NEAREST)
    if t == 256:
        b = io.BytesIO()
        im.save(b, "PNG")
        dados = b.getvalue()
    else:
        px = im.load()
        cor = b"".join(struct.pack("4B", px[x, y][2], px[x, y][1], px[x, y][0], px[x, y][3]) for y in range(t - 1, -1, -1) for x in range(t))
        dados = struct.pack("<IiiHHIIiiII", 40, t, t * 2, 1, 32, 0, 0, 0, 0, 0, 0) + cor + bytes((t + 31) // 32 * 4 * t)
    imagens.append((t, dados))
grupo = struct.pack("<HHH", 0, 1, len(imagens)) + b"".join(
    struct.pack("<BBBBHHIH", t % 256, t % 256, 0, 0, 1, 32, len(d), i + 1) for i, (t, d) in enumerate(imagens))


def bloco(chave, valor=b"", texto=False, filhos=()):
    cab = chave.encode("utf-16le") + b"\0\0"
    corpo = cab + bytes(-(6 + len(cab)) % 4) + valor
    for f in filhos:
        corpo += bytes(-(6 + len(corpo)) % 4) + f
    return struct.pack("<HHH", 6 + len(corpo), len(valor) // 2 if texto else len(valor), int(texto)) + corpo


n = [int(p) for p in versao.split(".")] + [0]
ms, ls = n[0] << 16 | n[1], n[2] << 16 | n[3]
fixo = struct.pack("<13I", 0xFEEF04BD, 0x10000, ms, ls, ms, ls, 0x3F, 0, 0x40004, 1, 0, 0, 0)
textos = {"CompanyName": "Erick Novaes", "FileDescription": "MyWin", "FileVersion": versao, "InternalName": "mywin", "LegalCopyright": "Erick Novaes, licença MIT",
          "OriginalFilename": "MyWin.exe", "ProductName": "MyWin", "ProductVersion": versao}
info = bloco("VS_VERSION_INFO", fixo, filhos=[
    bloco("StringFileInfo", texto=True, filhos=[bloco("041604B0", texto=True, filhos=[bloco(k, (v + "\0").encode("utf-16le"), True) for k, v in textos.items()])]),
    bloco("VarFileInfo", texto=True, filhos=[bloco("Translation", struct.pack("<HH", 0x0416, 1200))])])

k = ctypes.WinDLL("kernel32", use_last_error=True)
k.BeginUpdateResourceW.restype = wintypes.HANDLE
k.BeginUpdateResourceW.argtypes = [wintypes.LPCWSTR, wintypes.BOOL]
k.UpdateResourceW.argtypes = [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_void_p, wintypes.WORD, ctypes.c_char_p, wintypes.DWORD]
k.EndUpdateResourceW.argtypes = [wintypes.HANDLE, wintypes.BOOL]


def certo(ok):
    if not ok:
        raise ctypes.WinError(ctypes.get_last_error())
    return ok


h = certo(k.BeginUpdateResourceW(exe, False))
for i, (_, d) in enumerate(imagens):
    certo(k.UpdateResourceW(h, 3, i + 1, 0x0416, d, len(d)))
certo(k.UpdateResourceW(h, 14, 1, 0x0416, grupo, len(grupo)))
certo(k.UpdateResourceW(h, 16, 1, 0x0416, info, len(info)))
certo(k.EndUpdateResourceW(h, False))
print("ok", exe)
