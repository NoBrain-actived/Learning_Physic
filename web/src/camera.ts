type Bounds2D = { xMin: number; xMax: number; yMin: number; yMax: number };

export type OrthographicFrame = {
  centerX: number;
  centerY: number;
  width: number;
  height: number;
};

export function orthographicFrame(bounds: Bounds2D, aspect: number): OrthographicFrame {
  const safeAspect = Math.max(aspect, 0.01);
  const paddedWidth = Math.max(bounds.xMax - bounds.xMin, 0.1) * 1.1;
  const paddedHeight = Math.max(bounds.yMax - bounds.yMin, 0.1) * 1.1;
  const width = Math.max(paddedWidth, paddedHeight * safeAspect);
  return {
    centerX: (bounds.xMin + bounds.xMax) / 2,
    centerY: (bounds.yMin + bounds.yMax) / 2,
    width,
    height: width / safeAspect,
  };
}

export function worldUnitsForPixels(visibleWorldHeight: number, canvasPixels: number, pixels: number): number {
  return visibleWorldHeight * pixels / Math.max(canvasPixels, 1);
}
