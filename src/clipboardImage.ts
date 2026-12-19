const MAX_CLIPBOARD_EDGE = 3072;

export async function prepareClipboardImage(file: File, resize=true) {
  if(!['image/png','image/jpeg','image/gif','image/webp'].includes(file.type))throw Error('Unsupported image format.');
  // GIF and WebP may contain animation. Preserve the original frames.
  const bitmap = await createImageBitmap(file);
  try {
    const { width, height } = bitmap;
    const scale = MAX_CLIPBOARD_EDGE / Math.max(width, height);
    if (!resize || scale >= 1 || (file.type !== 'image/png' && file.type !== 'image/jpeg')) {
      return { file, width, height };
    }
    const canvas = new OffscreenCanvas(
      Math.max(1, Math.round(width * scale)),
      Math.max(1, Math.round(height * scale)),
    );
    const context = canvas.getContext('2d');
    if (!context) throw Error('Could not resize the clipboard image.');
    context.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
    bitmap.close();
    const resized = await canvas.convertToBlob({ type: file.type, quality: 0.94 }).finally(()=>{canvas.width=canvas.height=0;});
    return { file: new File([resized], file.name, { type: resized.type }), width, height };
  } finally {
    bitmap.close();
  }
}
