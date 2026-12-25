import {
  isUltraHdr,
  decodeUltraHdr,
  encodeUltraHdr,
  setLocation,
} from "open-ultrahdr";
setLocation("/runtime");
self.onmessage = async ({ data: { op, args } }) => {
  try {
    const value =
      op === "check"
        ? await isUltraHdr(args[0])
        : op === "decode"
          ? await decodeUltraHdr("image", args[0])
          : await encodeUltraHdr("image", args[0], args[1], {
              baseQuality: 98,
              gainMapQuality: 92,
            });
    self.postMessage({ value });
  } catch (e) {
    self.postMessage({ error: e.message });
  }
};
