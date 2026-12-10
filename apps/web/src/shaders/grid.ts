// Infinite drafting grid. Three decades of lines are drawn at once and
// cross-faded by zoom, so subdivisions appear and retire smoothly. Line
// coverage comes from screen-space derivatives: every line is one pixel wide
// at any distance and fades out before it can alias.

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
uniform vec3 uFocus;
uniform float uWpp;      // world units per pixel at the focus
uniform float uFade;     // radius where the grid dissolves
uniform float uMinor;
uniform float uMajor;
uniform float uOpacity;
varying vec2 vPlane;
varying vec3 vWorld;

float gridLine(vec2 p, float cell) {
  vec2 c = p / cell;
  vec2 w = fwidth(c);
  vec2 g = abs(fract(c - 0.5) - 0.5) / w;
  float line = 1.0 - min(min(g.x, g.y), 1.0);
  // Cells smaller than about three pixels turn to noise: retire them.
  return line * (1.0 - smoothstep(0.2, 0.45, max(w.x, w.y)));
}

void main() {
  float lod = log(uWpp * 40.0) / log(10.0);
  float base = floor(lod);
  float f = lod - base;
  float s0 = pow(10.0, base);
  float fine = gridLine(vPlane, s0) * (1.0 - f) * uMinor;
  float mid = gridLine(vPlane, s0 * 10.0) * mix(uMajor, uMinor, f);
  float coarse = gridLine(vPlane, s0 * 100.0) * uMajor;
  float a = max(fine, max(mid, coarse));

  vec2 ax = abs(vPlane) / fwidth(vPlane);
  float axis = (1.0 - min(min(ax.x, ax.y) / 1.25, 1.0)) * (uMajor * 1.9);
  vec3 col = mix(uColor, uAxisColor, step(a, axis));
  a = max(a, axis);

  float d = distance(vWorld, uFocus);
  a *= 1.0 - smoothstep(uFade * 0.45, uFade, d);
  if (a < 0.003) discard;
  gl_FragColor = vec4(col, a * uOpacity);
}
`;
