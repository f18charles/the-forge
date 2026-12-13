import { describe, expect, it } from "vitest";
import { terminalBus } from "./subscribe";

describe("terminalBus scrollback", () => {
  it("replays output that arrived before a listener attached", () => {
    terminalBus.emit("p-before", "hello ");
    let got = "";
    terminalBus.replay("p-before", (d) => (got += d));
    expect(got).toBe("hello ");
  });

  it("caps the buffer at 200 KB and keeps the tail", () => {
    const chunk = "x".repeat(1000);
    for (let i = 0; i < 300; i++) terminalBus.emit("p-big", chunk);
    terminalBus.emit("p-big", "END");
    let got = "";
    terminalBus.replay("p-big", (d) => (got += d));
    expect(got.length).toBeLessThanOrEqual(200 * 1024);
    expect(got.endsWith("END")).toBe(true);
  });

  it("clear forgets the buffer", () => {
    terminalBus.emit("p-clear", "data");
    terminalBus.clear("p-clear");
    let got = "";
    terminalBus.replay("p-clear", (d) => (got += d));
    expect(got).toBe("");
  });
});
