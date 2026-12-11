import { bundle } from '@/lib/content';

describe('the content bundle', () => {
  it('has the whole course', () => {
    expect(bundle.course.lessons).toHaveLength(114);
    // Every lesson a unit lists is in the bundle.
    const ids = new Set(bundle.course.lessons.map((lesson) => lesson.id));
    expect(
      bundle.course.units.flatMap((unit) => unit.lessons).filter((id) => !ids.has(id)),
    ).toEqual([]);
  });
});
