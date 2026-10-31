import type { Metadata } from "next";
import { DM_Sans, DM_Serif_Display, IBM_Plex_Mono } from "next/font/google";
import "./globals.css";
import { MobileNav, Sidebar } from "@/components/layout/Sidebar";
import { StatusBar } from "@/components/layout/StatusBar";

const sans = DM_Sans({ subsets: ["latin"], variable: "--font-dm-sans" });
const mono = IBM_Plex_Mono({ subsets: ["latin"], weight: ["400", "500", "600"], variable: "--font-plex-mono" });
const serif = DM_Serif_Display({ subsets: ["latin"], weight: "400", variable: "--font-dm-serif" });

export const metadata: Metadata = {
  title: { default: "Crypto Oracle", template: "%s | Crypto Oracle" },
  description: "Crypto price forecasts with a measured track record, running on your own computer.",
  icons: { icon: "/icon.svg" },
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className={`${sans.variable} ${mono.variable} ${serif.variable}`}>
      <body className="flex h-dvh overflow-hidden font-sans">
        <Sidebar />
        <div className="flex min-w-0 flex-1 flex-col">
          <MobileNav />
          <StatusBar />
          <main className="oracle-bg-ambient flex-1 overflow-y-auto">{children}</main>
        </div>
      </body>
    </html>
  );
}
