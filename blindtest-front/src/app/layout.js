import "./globals.css";

export const metadata = {
  title: "Blind Test",
  description: "Christmas blind test: buzz first, name the song!",
};

export const viewport = {
  width: "device-width",
  initialScale: 1,
  maximumScale: 1,
  themeColor: "#0f1d17",
};

export default function RootLayout({ children }) {
  return (
    <html lang="en">
      <body>{children}</body>
    </html>
  );
}
