"""Isolated local decoder and persistent bilingual OCR worker."""
import base64
import io
import sys
from PIL import Image, ImageOps, ImageCms

if sys.argv[1] == "ocr":
    import tesserocr
    sys.stdout.reconfigure(encoding="utf-8")
    with tesserocr.PyTessBaseAPI(path="./tessdata", lang="chi_sim+eng") as api:
        print("zh-Hans+en-Tesseract", flush=True)
        for line in sys.stdin:
            try:
                with Image.open(base64.b64decode(line).decode()) as photo:
                    api.SetImage(photo)
                    print("OK " + " ".join(api.GetUTF8Text().split()), flush=True)
            except Exception:
                print("ERROR", flush=True)
else:
    import pillow_heif
    pillow_heif.register_heif_opener()
    with Image.open(sys.argv[2]) as photo:
        if photo.width * photo.height > 80000000:
            raise ValueError("image dimensions")
        profile = photo.info.get("icc_profile")
        photo = ImageOps.exif_transpose(photo).convert("RGB")
        if profile:
            photo = ImageCms.profileToProfile(photo, io.BytesIO(profile), ImageCms.createProfile("sRGB"))
        photo.save(sys.stdout.buffer, format="PNG", compress_level=1)
