"use client";

// One page, two ways in: the workspace, or (opened from the QR code on a big
// screen) the same workspace presenting to that screen.

import { useEffect, useState } from "react";
import { readPairing, type Pairing } from "@/lib/remote";
import Workspace from "./Workspace";

export default function App() {
  // Decided on the client: the pairing lives in the address's fragment, which the server never sees.
  const [face, setFace] = useState<{ pairing: Pairing | null } | null>(null);
  useEffect(() => setFace({ pairing: readPairing() }), []);
  if (!face) return null;
  return <Workspace pairing={face.pairing} />;
}
