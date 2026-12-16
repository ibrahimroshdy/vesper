import { describe, expect, it } from "vitest";
import { exportFileName } from "./export-name";

describe("the export's file name", () => {
  it("is the hub's, from its Content-Disposition", () => {
    expect(exportFileName('attachment; filename="vesper-export-2026-12-09.yaml"', new Date("2026-12-09T10:00:00Z"))).toBe(
      "vesper-export-2026-12-09.yaml",
    );
    expect(exportFileName("attachment; filename=vesper-export-2026-12-08.yaml", new Date())).toBe("vesper-export-2026-12-08.yaml");
  });
  it("never the nightly backup's name, even when the hub says nothing", () => {
    const name = exportFileName(null, new Date(2026, 11, 9, 12));
    expect(name).toBe("vesper-export-2026-12-09.yaml");
    expect(exportFileName("attachment", new Date(2026, 11, 9, 12))).toBe(name);
  });
  it("keeps only a plain file name", () => {
    expect(exportFileName('attachment; filename="../../etc/x.yaml"', new Date(2026, 11, 9, 12))).toBe("x.yaml");
  });
});
