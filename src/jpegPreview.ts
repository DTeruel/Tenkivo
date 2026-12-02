const previews = new Map<string, Blob>();
let retainedCharacters = 0;

// Originals are kept with the project. This bounded, in-memory cache is shared by canvas views.
export async function jpegPreview(source: string): Promise<Blob | undefined> {
  const cached = previews.get(source);
  if (cached) return cached;
  const original = await (await fetch(source)).blob();
  const bitmap = await createImageBitmap(original);
  try {
    const scale = 768 / Math.max(bitmap.width, bitmap.height);
    if (scale >= 1) return;
    const canvas = document.createElement('canvas');
    canvas.width = Math.max(1, Math.round(bitmap.width * scale));
    canvas.height = Math.max(1, Math.round(bitmap.height * scale));
    const context = canvas.getContext('2d');
    if (!context) return;
    context.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
    const preview = await new Promise<Blob | null>(resolve => canvas.toBlob(resolve, 'image/jpeg', 0.8));
    if (!preview) return;
    if (source.length <= 8_000_000 && !previews.has(source)) {
      while (retainedCharacters + source.length > 8_000_000 || previews.size >= 24) {
        const oldest = previews.keys().next().value;
        if (oldest === undefined) break;
        retainedCharacters -= oldest.length;
        previews.delete(oldest);
      }
      previews.set(source, preview);
      retainedCharacters += source.length;
    }
    return preview;
  } finally { bitmap.close(); }
}
