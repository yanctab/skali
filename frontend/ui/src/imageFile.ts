// What the server would refuse as an uploaded image, checked before the file is
// sent. The server looks at the content and has the last word.

export const imageTypes = ["image/png", "image/webp", "image/jpeg"];

const maxBytes = { logo: 1024 * 1024, background: 2 * 1024 * 1024 };

export type ImageKind = keyof typeof maxBytes;

/** The server's reason for refusing such a file, or null when it may be sent. */
export function imageProblem(kind: ImageKind, file: { type: string; size: number }) {
  if (!imageTypes.includes(file.type)) {
    return "unsupported_image";
  }
  return file.size > maxBytes[kind] ? "image_too_large" : null;
}
