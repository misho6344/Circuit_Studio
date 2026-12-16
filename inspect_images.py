import glob
import os
import struct

for path in sorted(glob.glob(r"..\attachments\*.png")):
    with open(path, "rb") as f:
        head = f.read(32)
    kind = "PNG" if head.startswith(b"\x89PNG\r\n\x1a\n") else "JPEG" if head.startswith(b"\xff\xd8\xff") else "unknown"
    width = height = None
    if kind == "PNG" and len(head) >= 24:
        width, height = struct.unpack(">II", head[16:24])
    print(f"{os.path.basename(path)}\t{kind}\t{width}x{height}\t{os.path.getsize(path)} bytes\t{head[:16].hex()}")
