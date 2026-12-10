// Translucent solid. A Fresnel term brightens faces that turn away from the
// eye, so the silhouette reads like the edge of a glass block; a soft key
// light keeps the faces apart. `uSelect` adds an amber rim to the selection.

export const glassVertex = /* glsl */ `
varying vec3 vNormalView;
varying vec3 vNormalWorld;
varying vec3 vView;
void main() {
  vec4 mv = modelViewMatrix * vec4(position, 1.0);
  vNormalView = normalMatrix * normal;
  vNormalWorld = normalize(mat3(modelMatrix) * normal);
  vView = -mv.xyz;
  gl_Position = projectionMatrix * mv;
}
`;

export const glassFragment = /* glsl */ `
uniform vec3 uTint;
uniform vec3 uRim;
uniform vec3 uGlow;
uniform float uOpacity;
uniform float uSelect;
uniform float uBack;   // 1 when drawing the far side
varying vec3 vNormalView;
varying vec3 vNormalWorld;
varying vec3 vView;

void main() {
  vec3 n = normalize(vNormalView);
  vec3 v = normalize(vView);
  float facing = abs(dot(n, v));
  float fres = pow(1.0 - facing, 2.2);
  float key = 0.5 + 0.5 * dot(vNormalWorld, normalize(vec3(-0.35, -0.5, 0.8)));
  vec3 col = uTint * (0.78 + 0.3 * key);
  col = mix(col, uRim, fres * 0.75);
  col = mix(col, uGlow, uSelect * (0.25 + 0.75 * fres));
  float alpha = mix(uOpacity, min(1.0, uOpacity + 0.5), fres);
  alpha *= mix(1.0, 0.55, uBack);
  alpha = min(1.0, alpha + uSelect * 0.12);
  gl_FragColor = vec4(col, alpha);
}
`;
