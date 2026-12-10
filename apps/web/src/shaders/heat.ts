// Continuous vertex-attribute heatmap for surfaces z = f(x, y). The scalar is
// the slope |grad f| scaled to 0..1: flat ground stays cool, steep ground
// warms toward amber. Level contours are drawn from the true height.

export const heatVertex = /* glsl */ `
attribute float aScalar;
varying float vScalar;
varying float vHeight;
varying vec3 vNormalWorld;
void main() {
  vScalar = aScalar;
  vHeight = position.z;
  // The mesh is stretched along z for display; normals need the inverse transpose.
  vNormalWorld = normalize(mat3(transpose(inverse(modelMatrix))) * normal);
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}
`;

export const heatFragment = /* glsl */ `
uniform vec3 uCool;
uniform vec3 uMid;
uniform vec3 uHot;
uniform vec3 uInk;
uniform float uContour;   // height between contour lines
uniform float uOpacity;
varying float vScalar;
varying float vHeight;
varying vec3 vNormalWorld;

void main() {
  float t = clamp(vScalar, 0.0, 1.0);
  vec3 col = t < 0.5 ? mix(uCool, uMid, t * 2.0) : mix(uMid, uHot, t * 2.0 - 1.0);
  vec3 n = normalize(vNormalWorld) * (gl_FrontFacing ? 1.0 : -1.0);
  float key = 0.5 + 0.5 * dot(n, normalize(vec3(-0.35, -0.5, 0.8)));
  col *= 0.72 + 0.36 * key;
  float h = vHeight / uContour;
  float line = 1.0 - min(abs(fract(h - 0.5) - 0.5) / fwidth(h), 1.0);
  col = mix(col, uInk, line * 0.35);
  gl_FragColor = vec4(col, uOpacity);
}
`;
