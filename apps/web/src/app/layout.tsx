import type { Metadata } from "next";
import "./globals.css";

export const metadata: Metadata = {
  title: "Nhodo",
  description:
    "A modern digital interpretation of the traditional Southern African pebble game.",
};

export default function RootLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  return (
    <html lang="en">
      <body>{children}</body>
    </html>
  );
}
