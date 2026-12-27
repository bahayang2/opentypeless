type SegmenterConstructor = new (
  locale: undefined,
  options: { granularity: 'grapheme' },
) => { segment: (text: string) => Iterable<{ segment: string }> }

let segmenter: InstanceType<SegmenterConstructor> | undefined

export function* graphemes(text: string) {
  const Segmenter = (Intl as typeof Intl & { Segmenter?: SegmenterConstructor }).Segmenter
  if (!Segmenter) {
    yield* text
    return
  }
  segmenter ??= new Segmenter(undefined, { granularity: 'grapheme' })
  for (const item of segmenter.segment(text)) yield item.segment
}

export function textPreview(text: string, limit: number): string {
  if (text.length <= limit) return text
  const preview: string[] = []
  for (const item of graphemes(text)) {
    if (preview.length >= limit) return `${preview.join('')}…`
    preview.push(item)
  }
  return text
}
