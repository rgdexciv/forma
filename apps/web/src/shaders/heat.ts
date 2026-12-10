// Continuous vertex-attribute heatmap for surfaces z = f(x, y). The scalar is
// the slope |grad f| scaled to 0..1 and runs up a five-step ramp that also
// climbs steadily in lightness, so it reads without colour vision. Level
// contours come from the true height, every fifth one heavier; mesh lines from
// x and y. With `uFlat` set the same buffers lie down as a map on the floor.

import { studio } from "./studio";

export const heatVertex = /* glsl */ `
attribute float aScalar;
uniform float uFlat;
uniform float uFloor;
varying float vScalar;
varying float vHeight;
varying vec2 vPlan;
varying vec3 vNormalWorld;
varying vec3 vWorld;
void main() {
  vScalar = aScalar;
  vHeight = position.z;
  vPlan = position.xy;
  // The mesh is stretched along z for display; normals need the inverse transpose.
  vNormalWorld = normalize(mat3(transpose(inverse(modelMatrix))) * normal);
  vec4 world = modelMatrix * vec4(position, 1.0);
  if (uFlat > 0.5) world.z = uFloor;
  vWorld = world.xyz;
  gl_Position = projectionMatrix * viewMatrix * world;
}
`;

export const heatFragment = /* glsl */ `
uniform vec3 uRamp[5];
uniform vec3 uInk;
uniform float uContour;   // height between contour lines
uniform float uMesh;      // spacing of the x and y lines; 0 hides them
uniform float uLines;     // 1 draws the contours
uniform float uOpacity;
uniform float uFlat;
uniform float uHalf;
varying float vScalar;
varying float vHeight;
varying vec2 vPlan;
varying vec3 vNormalWorld;
varying vec3 vWorld;
${studio}

vec3 ramp(float t) {
  float x = clamp(t, 0.0, 1.0) * 4.0;
  vec3 c = mix(uRamp[0], uRamp[1], clamp(x, 0.0, 1.0));
  c = mix(c, uRamp[2], clamp(x - 1.0, 0.0, 1.0));
  c = mix(c, uRamp[3], clamp(x - 2.0, 0.0, 1.0));
  return mix(c, uRamp[4], clamp(x - 3.0, 0.0, 1.0));
}
float level(float h, float width) {
  return 1.0 - smoothstep(width - 0.5, width + 0.5, abs(fract(h - 0.5) - 0.5) / fwidth(h));
}

void main() {
  vec3 col = ramp(vScalar);
  float h = vHeight / uContour;
  float lines = max(level(h, 0.6) * 0.34, level(h / 5.0, 1.1) * 0.62) * uLines;
  if (uFlat > 0.5) {
    vec2 rim = smoothstep(vec2(uHalf), vec2(uHalf * 0.8), abs(vPlan));
    float a = uOpacity * (0.35 + 0.65 * rim.x * rim.y);
    gl_FragColor = vec4(mix(col, uInk, lines * 0.8), a);
    return;
  }
  vec3 n = normalize(vNormalWorld) * (gl_FrontFacing ? 1.0 : -1.0);
  vec3 v = normalize(cameraPosition - vWorld);
  float key = keyLight(n);
  float rim = pow(1.0 - abs(dot(n, v)), 3.0);
  col *= 0.6 + 0.5 * key;
  col *= gl_FrontFacing ? 1.0 : 0.8;
  float light = studioLight(reflect(-v, n));
  float spec = pow(max(0.0, dot(reflect(-v, n), normalize(vec3(-0.35, -0.5, 0.8)))), 28.0);
  col += vec3(0.1) * light + vec3(0.3) * spec + col * rim * 0.25;
  if (uMesh > 0.0) {
    vec2 g = abs(fract(vPlan / uMesh - 0.5) - 0.5) / fwidth(vPlan / uMesh);
    col = mix(col, vec3(1.0), (1.0 - min(min(g.x, g.y), 1.0)) * 0.2);
  }
  col = mix(col, uInk, lines);
  gl_FragColor = vec4(col, uOpacity);
}
`;
