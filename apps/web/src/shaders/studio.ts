// A small photo studio, shared by every lit material. World space is Z up.
// Three soft boxes are placed by direction only, so highlights travel across
// the faces as the camera orbits, the way they do on a real polished block.

export const studio = /* glsl */ `
float softbox(vec3 d, vec3 c, vec2 size, float soft) {
  float k = dot(d, c);
  if (k <= 0.02) return 0.0;
  vec3 u = normalize(cross(c, vec3(0.0, 0.0, 1.0)));
  vec3 v = cross(u, c);
  vec3 p = d / k - c;
  // Turn the box a little: its edges then cross a face on the diagonal.
  vec2 q = vec2(dot(p, u), dot(p, v));
  q = abs(vec2(q.x * 0.906 - q.y * 0.423, q.x * 0.423 + q.y * 0.906));
  vec2 a = 1.0 - smoothstep(size - soft, size + soft, q);
  return a.x * a.y;
}

float studioLight(vec3 d) {
  float top = softbox(d, normalize(vec3(-0.62, 0.56, 0.55)), vec2(0.34, 0.5), 0.12);
  float strip = softbox(d, normalize(vec3(0.74, 0.5, -0.42)), vec2(0.07, 1.4), 0.05);
  strip += 0.45 * softbox(d, normalize(vec3(0.56, 0.72, -0.42)), vec2(0.018, 1.4), 0.016);
  float side = softbox(d, normalize(vec3(-0.72, -0.5, -0.4)), vec2(0.09, 1.4), 0.07);
  float fill = softbox(d, normalize(vec3(0.2, -0.9, 0.4)), vec2(0.5, 0.3), 0.3);
  return top + 0.85 * strip + 0.7 * side + 0.3 * fill;
}

float keyLight(vec3 n) {
  return 0.5 + 0.5 * dot(n, normalize(vec3(-0.35, -0.5, 0.8)));
}
`;
