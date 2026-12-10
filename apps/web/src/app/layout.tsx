import type { Metadata, Viewport } from "next";
import { Instrument_Sans, STIX_Two_Text } from "next/font/google";
import "./globals.css";

// Instrument Sans for all the chrome: even, quiet, and its figures keep one width
// without turning into typewriter digits, so readings can change under the hand.
const sans = Instrument_Sans({ subsets: ["latin"], variable: "--font-instrument", display: "swap" });
// STIX Two: the face of typeset mathematics, for every variable and equation.
const stix = STIX_Two_Text({ subsets: ["latin", "greek"], weight: ["400", "500"], style: ["normal", "italic"], variable: "--font-stix", display: "swap" });

export const metadata: Metadata = {
  title: "Forma",
  description: "Sketch a shape, pull it into 3D and bind live equations to it. Free for every classroom and workshop.",
};

export const viewport: Viewport = {
  width: "device-width",
  initialScale: 1,
  themeColor: [
    { media: "(prefers-color-scheme: light)", color: "#F8FAFC" },
    { media: "(prefers-color-scheme: dark)", color: "#0B0F19" },
  ],
};

// Set the theme before first paint so the canvas never flashes the wrong ground.
const themeScript = `try{var t=localStorage.getItem('forma-theme');if(t!=='light'&&t!=='dark'){t=matchMedia('(prefers-color-scheme: dark)').matches?'dark':'light'}document.documentElement.dataset.theme=t}catch(e){document.documentElement.dataset.theme='light'}`;

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className={`${sans.variable} ${stix.variable}`} suppressHydrationWarning>
      <head>
        <script dangerouslySetInnerHTML={{ __html: themeScript }} />
      </head>
      <body>{children}</body>
    </html>
  );
}
