// Screen-space lines. Each segment is a quad whose vertices know both ends,
// so the line keeps a constant pixel width from any angle. Every segment is a
// capsule, so corners join round. One program serves four jobs through `uMode`:
//   0  plain stroke (edges, dimension lines)
//   1  ink reveal: fragments beyond `uReveal` along the path are not drawn yet
//   2  stress heatmap: the scalar is -1 (compression, red) .. +1 (tension, blue),
//      shaded across its width as a round steel bar

export const lineVertex = /* glsl */ `
attribute vec3 aOther;
attribute vec2 aParam;   // x: side (-1, +1), y: +1 at the start of the segment, -1 at its end
attribute float aScalar;
uniform vec2 uResolution;
uniform float uWidth;
uniform float uMode;
varying vec4 vLine;      // across, along, length (pixels), all times w
varying vec2 vDir;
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
  if (uMode > 1.5) width *= 1.0 + 1.1 * abs(aScalar);
  // Room on every side for the round cap and a one-pixel soft edge.
  float half_w = width * 0.5;
  float pad = half_w + 1.0;
  vec2 offset = normal * aParam.x * pad - dir * aParam.y * pad;
  here.xy += offset / half_res * here.w;
  gl_Position = here;
  // These run straight across the screen, not across the world: carry w along
  // and divide it out again so perspective does not bend them.
  vLine = vec4(aParam.x * pad, aParam.y > 0.0 ? -pad : len + pad, len, 1.0) * here.w;
  vDir = dir;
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
uniform float uDash;     // dash period in pixels; 0 for solid
uniform float uSoft;     // 1 turns the stroke into a soft halo
varying vec4 vLine;
varying vec2 vDir;
varying float vHalf;
varying float vScalar;

void main() {
  vec3 l = vLine.xyz / vLine.w;
  float beyond = max(max(-l.y, l.y - l.z), 0.0);
  float d = length(vec2(beyond, l.x));
  float a = clamp(vHalf + 0.5 - d, 0.0, 1.0);
  if (uSoft > 0.5) {
    float t = clamp(1.0 - d / max(vHalf, 1e-3), 0.0, 1.0);
    a = t * t;
  }
  vec3 col = uColor;
  if (uMode > 0.5 && uMode < 1.5) {
    // Ink: a soft leading edge travels along the path.
    float lead = fwidth(vScalar) * 2.0 + 0.002;
    a *= 1.0 - smoothstep(uReveal - lead, uReveal, vScalar);
  } else if (uMode > 1.5) {
    float t = clamp(vScalar, -1.0, 1.0);
    vec3 hot = t < 0.0 ? uCompression : uTension;
    col = mix(uNeutral, hot, pow(abs(t), 0.7));
    // Light the bar as a cylinder: normal from the position across it, lamp up and to the left.
    float x = clamp(l.x / max(vHalf, 1e-3), -1.0, 1.0);
    vec3 n = vec3(vec2(-vDir.y, vDir.x) * x, sqrt(max(0.0, 1.0 - x * x)));
    float key = max(0.0, dot(n, normalize(vec3(-0.4, 0.75, 0.6))));
    float spec = pow(max(0.0, dot(n, normalize(vec3(-0.25, 0.5, 0.95)))), 26.0);
    col = col * (0.74 + 0.42 * key) + vec3(0.42) * spec;
  }
  if (uDash > 0.0) {
    float q = abs(fract(l.y / uDash) - 0.5) * uDash;
    a *= clamp(uDash * 0.29 - q + 0.5, 0.0, 1.0);
  }
  if (a < 0.01) discard;
  gl_FragColor = vec4(col, a * uOpacity);
}
`;
