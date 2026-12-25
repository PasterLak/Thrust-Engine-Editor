uniform vec3 stone_color = vec3(0.75, 0.73, 0.7);
uniform float size = 1.4;
uniform vec3 vein_color = vec3(0.09, 0.11, 0.1);

void dressSurface(inout Dress dress) {
    vec3 p = dress.place * size;
    float bent = fbm(p.xy * 1.7 + p.z) * 5.0 + fbm(p.zy * 3.1) * 2.5;
    float vein = pow(1.0 - abs(sin(p.x * 1.3 + p.y * 2.1 + bent)), 7.0);
    dress.color = mix(stone_color, vein_color, vein * 0.85);
    dress.metal = 0.0;
    dress.roughness = 0.12 + vein * 0.2;
}
