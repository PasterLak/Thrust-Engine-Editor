uniform vec3 hot_color = vec3(6.0, 1.4, 0.2);
uniform float speed = 0.3;
uniform float size = 1.5;

void dressSurface(inout Dress dress) {
    vec2 p = (dress.place.xz + dress.place.y) * size;
    float slow = dress.time * speed;
    float crust = fbm(p + fbm(p * 0.7 + slow) * 1.6);
    float crack = ramp(0.5, 0.36, crust);
    dress.color = mix(vec3(0.03, 0.025, 0.024), vec3(0.1, 0.02, 0.0), crack);
    dress.glow = hot_color * crack * crack * (0.7 + 0.3 * sin(slow * 4.0 + crust * 20.0));
    dress.metal = 0.0;
    dress.roughness = 0.9;
}
