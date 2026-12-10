// Screen-space lines. Each segment is a quad whose vertices know both ends,
// so the line keeps a constant pixel width from any angle. One program serves
// three jobs through `uMode`:
//   0  plain stroke (edges, dimension lines)
//   1  ink reveal: fragments beyond `uReveal` along the path are not drawn yet
//   2  stress heatmap: the scalar is -1 (compression, red) .. +1 (tension, blue)

export const lineVertex = /* glsl */ `
attribute vec3 aOther;
attribute vec2 aParam;   // x: side (-1, +1), y: +1 at the start of the segment, -1 at its end
attribute float aScalar;
uniform vec2 uResolution;
uniform float uWidth;
uniform float uMode;
varying float vPx;
varying float vHalf;
varying float vScalar;

void main() {
  vec4 here = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
  vec4 there = projectionMatrix * modelViewMatrix * vec4(aOther, 1.0);
  vec2 half_res = uResolution * 0.5;
  vec2 a = here.xy / max(here.w, 1e-5) * half_res;
  vec2 b = there.xy / max(there.w, 1e-5) * half_res;
  vec2 dir = (b - a) * aParam.y;
  float len = length(dir);
  dir = len > 1e-4 ? dir / len : vec2(1.0, 0.0);
  vec2 normal = vec2(-dir.y, dir.x);
  float width = uWidth;
  if (uMode > 1.5) width *= 1.0 + 1.6 * abs(aScalar);
  // The quad is one pixel wider than the line on each side, room for a soft edge.
  // Half a width of cap past each end closes the corners.
  float half_w = width * 0.5;
  float pad = half_w + 1.0;
  vec2 offset = normal * aParam.x * pad - dir * aParam.y * half_w;
  here.xy += offset / half_res * here.w;
  gl_Position = here;
  vPx = aParam.x * pad;
  vHalf = half_w;
  vScalar = aScalar;
}
`;

export const lineFragment = /* glsl */ `
uniform vec3 uColor;
uniform vec3 uTension;
uniform vec3 uCompression;
uniform vec3 uNeutral;
uniform float uOpacity;
uniform float uMode;
uniform float uReveal;
uniform float uDash;     // dash period in path fraction; 0 for solid
varying float vPx;
varying float vHalf;
varying float vScalar;

void main() {
  float a = clamp(vHalf + 0.5 - abs(vPx), 0.0, 1.0);
  vec3 col = uColor;
  if (uMode > 0.5 && uMode < 1.5) {
    // Ink: a soft leading edge travels along the path.
    float lead = fwidth(vScalar) * 2.0 + 0.002;
    a *= 1.0 - smoothstep(uReveal - lead, uReveal, vScalar);
  } else if (uMode > 1.5) {
    float t = clamp(vScalar, -1.0, 1.0);
    vec3 hot = t < 0.0 ? uCompression : uTension;
    col = mix(uNeutral, hot, pow(abs(t), 0.7));
  }
  if (uDash > 0.0) {
    a *= step(0.5, fract(vScalar / uDash));
  }
  if (a < 0.01) discard;
  gl_FragColor = vec4(col, a * uOpacity);
}
`;
