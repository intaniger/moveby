/// An error of the library: a stable `code`, and a `message` a person can read. The `.wasm` carries codes
/// only (the engine never ships English), so every message lives on this side of the seam.
export class MovebyError extends Error {
  readonly code: string;

  constructor(code: string, message: string) {
    super(message);
    this.name = "MovebyError";
    this.code = code;
  }
}
