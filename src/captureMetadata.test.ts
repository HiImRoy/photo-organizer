import { describe, expect, it } from "vitest";

import { captureMetadataValueLabel } from "./captureMetadata";

describe("capture metadata labels", () => {
  it("formats canonical numeric values with readable units", () => {
    expect(captureMetadataValueLabel("camera", "Canon EOS R5")).toBe("Canon EOS R5");
    expect(captureMetadataValueLabel("lens", "RF 50mm F1.2")).toBe("RF 50mm F1.2");
    expect(captureMetadataValueLabel("focalLength", "50")).toBe("50 mm");
    expect(captureMetadataValueLabel("shutter", "0.008")).toBe("1/125 s");
    expect(captureMetadataValueLabel("shutter", "0.3")).toBe("0.3 s");
    expect(captureMetadataValueLabel("aperture", "2.8")).toBe("f/2.8");
    expect(captureMetadataValueLabel("iso", "800")).toBe("ISO 800");
  });
});
