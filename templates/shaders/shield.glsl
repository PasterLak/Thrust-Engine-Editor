uniform vec3 rim_color = vec3(0.2, 1.2, 3.0);
uniform float speed = 3.0;
uniform float size = 6.0;

void dressSurface(inout Dress dress) {
    vec2 p = (dress.place.xy + dress.place.zy * vec2(0.7, 0.0)) * size;
    vec2 cell = vec2(1.0, 1.7320508);
    vec2 a = mod(p, cell) - cell * 0.5;
    vec2 b = mod(p - cell * 0.5, cell) - cell * 0.5;
    vec2 c = abs(dot(a, a) < dot(b, b) ? a : b);
    float edge = ramp(0.4, 0.49, max(c.x, dot(c, vec2(0.5, 0.8660254))));
    float wave = pow(0.5 + 0.5 * sin(dress.place.y * 6.0 - dress.time * speed), 8.0);
    float rim = pow(1.0 - abs(dot(dress.normal, dress.view)), 3.0);
    dress.color = vec3(0.01, 0.02, 0.04);
    dress.glow = rim_color * (edge * (0.25 + wave * 2.0) + rim * 0.8);
    dress.metal = 0.0;
    dress.roughness = 0.2;
}
