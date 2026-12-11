// Infinite drafting grid. Three decades of lines are drawn at once and
// cross-faded by zoom, so subdivisions appear and retire smoothly. Line
// coverage comes from screen-space derivatives: every line is one pixel wide
// at any distance and fades out before it can alias. Major crossings carry a
// small register mark, and the cells under a drawing tool light up.

export const gridVertex = /* glsl */ `
varying vec2 vPlane;
varying vec3 vWorld;
void main() {
  vPlane = position.xy;
  vec4 world = modelMatrix * vec4(position, 1.0);
  vWorld = world.xyz;
  gl_Position = projectionMatrix * viewMatrix * world;
}
`;

export const gridFragment = /* glsl */ `
uniform vec3 uColor;
uniform vec3 uAxisColor;
uniform vec3 uHot;
uniform vec3 uFocus;
uniform vec4 uCursor;    // xy on the plane, z radius, w strength
uniform float uWpp;      // world units per pixel at the focus
uniform float uFade;     // radius where the grid dissolves
uniform float uMinor;
uniform float uMajor;
uniform float uOpacity;
uniform float uReveal;   // 0..1, the grid spreading out from the focus on load
uniform float uStep;     // the snapping step, lit under a drawing tool
varying vec2 vPlane;
varying vec3 vWorld;

// Distance in pixels to the nearest line of each family, and how far the
// cells have shrunk toward noise.
vec3 cell(vec2 p, float size) {
  vec2 c = p / size;
  vec2 w = fwidth(c);
  return vec3(abs(fract(c - 0.5) - 0.5) / w, max(w.x, w.y));
}
float ink(vec3 g) {
  float line = 1.0 - min(min(g.x, g.y), 1.0);
  return line * (1.0 - smoothstep(0.14, 0.4, g.z));
}
float mark(vec3 g, float arm) {
  float line = 1.0 - min(min(g.x, g.y) / 1.1, 1.0);
  return line * (1.0 - smoothstep(arm - 1.0, arm, max(g.x, g.y))) * (1.0 - smoothstep(0.02, 0.06, g.z));
}

void main() {
  float lod = log(uWpp * 40.0) / log(10.0);
  float base = floor(lod);
  float f = lod - base;
  float s0 = pow(10.0, base);
  vec3 g0 = cell(vPlane, s0);
  vec3 g1 = cell(vPlane, s0 * 10.0);
  vec3 g2 = cell(vPlane, s0 * 100.0);
  float fine = ink(g0) * (1.0 - f) * uMinor;
  float mid = ink(g1) * mix(uMajor, uMinor, f);
  float coarse = ink(g2) * uMajor;
  float a = max(fine, max(mid, coarse));
  a = max(a, mark(g1, 4.5) * (1.0 - f) * uMajor * 2.1);
  a = max(a, mark(g2, 5.5) * uMajor * 2.1);

  vec2 ax = abs(vPlane) / fwidth(vPlane);
  float axis = (1.0 - min(min(ax.x, ax.y) / 1.15, 1.0)) * (uMajor * 2.0);
  vec3 col = mix(uColor, uAxisColor, step(a, axis));
  a = max(a, axis);

  // Under a drawing tool the nearby lines wake up.
  float near = uCursor.w * (1.0 - smoothstep(0.0, uCursor.z, distance(vPlane, uCursor.xy)));
  float lit = max(ink(cell(vPlane, uStep)), ink(g1) * 0.55);
  col = mix(col, uHot, near * 0.85);
  a = max(a, lit * near * 0.75);

  float d = distance(vWorld, uFocus);
  a *= 1.0 - smoothstep(uFade * 0.22, uFade, d);
  float front = uReveal * uFade * 1.25;
  a *= 1.0 - smoothstep(front * 0.7, front + 1e-4, d);
  if (a < 0.003) discard;
  gl_FragColor = vec4(col, a * uOpacity);
}
`;
