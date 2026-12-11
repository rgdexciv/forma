"use client";

// One page, two faces: the workspace, or (when opened from the QR code on a
// big screen) the phone remote, which never loads the geometry engine.

import { useEffect, useState } from "react";
import { readPairing, type Pairing } from "@/lib/remote";
import Remote from "./Remote";
import Workspace from "./Workspace";

export default function App() {
  // Decided on the client: the pairing lives in the address's fragment, which the server never sees.
  const [face, setFace] = useState<{ remote: Pairing | null } | null>(null);
  useEffect(() => setFace({ remote: readPairing() }), []);
  if (!face) return null;
  return face.remote ? <Remote pairing={face.remote} /> : <Workspace />;
}
