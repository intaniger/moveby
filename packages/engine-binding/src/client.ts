"use client";

import { useEffect, useState } from "react";

type WasmEngine = typeof import("@repo/wasm-engine");

export function useWasmEngine() {
  const [wasm, setWasm] = useState<WasmEngine | null>(null);
  const [error, setError] = useState<unknown>(null);

  useEffect(() => {
    let alive = true;

    import("@repo/wasm-engine")
      .then((mod) => {
        if (alive) setWasm(mod);
      })
      .catch((err) => {
        if (alive) setError(err);
      });

    return () => {
      alive = false;
    };
  }, []);

  return {
    wasm,
    error,
    ready: wasm !== null,
  };
}
