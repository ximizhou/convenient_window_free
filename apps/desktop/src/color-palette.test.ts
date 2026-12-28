// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { applyPaletteAttribute, normalizePalette } from "./color-palette";

describe("color palettes", () => {
  it("keeps classic as the safe fallback", () => {
    expect(normalizePalette(undefined)).toBe("classic");
    expect(normalizePalette("unknown")).toBe("classic");
    expect(normalizePalette("silver")).toBe("silver");
  });

  it("uses only one root attribute for the active palette", () => {
    document.documentElement.dataset.palette = "stale";
    applyPaletteAttribute("light", "mist", "warm");
    expect(document.documentElement.dataset.palette).toBe("light-mist");
    applyPaletteAttribute("dark", "mist", "warm");
    expect(document.documentElement.dataset.palette).toBe("dark-warm");
    applyPaletteAttribute("dark", "mist", "classic");
    expect(document.documentElement.dataset.palette).toBeUndefined();
  });
});
