// What the server would refuse as a logo, checked before the file is sent. The
// server looks at the content and has the last word.

export const logoTypes = ["image/png", "image/webp", "image/jpeg"];

const maxBytes = 1024 * 1024;

/** The server's reason for refusing such a file, or null when it may be sent. */
export function logoProblem(file: { type: string; size: number }) {
  if (!logoTypes.includes(file.type)) {
    return "unsupported_image";
  }
  return file.size > maxBytes ? "image_too_large" : null;
}
