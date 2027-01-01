// A separate SDL2 game loop. Drive the player across a gate and return to rest.
#include <SDL2/SDL.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <fcntl.h>
#include <linux/input.h>
#include <sys/ioctl.h>
#include <unistd.h>
#pragma weak SDL_JoystickPathForIndex

static int matches(int index, const char *path) {
    if (SDL_JoystickPathForIndex) {
        const char *actual = SDL_JoystickPathForIndex(index);
        return actual && !strcmp(actual, path);
    }
    // Older SDL2 runtimes expose model and revision but no event path.
    struct input_id id = {0};
    int fd = open(path, O_RDONLY);
    if (fd < 0) return 0;
    int rc = ioctl(fd, EVIOCGID, &id);
    close(fd);
    return rc >= 0 && SDL_JoystickGetDeviceVendor(index) == id.vendor
        && SDL_JoystickGetDeviceProduct(index) == id.product
        && SDL_JoystickGetDeviceProductVersion(index) == id.version;
}
int main(int argc, char **argv) {
    if (argc != 2 || SDL_Init(SDL_INIT_GAMECONTROLLER)) return 2;
    SDL_GameController *pads[32] = {0};
    int n = 0;
    for (int i = 0; i < SDL_NumJoysticks() && n < 32; i++) {
        if (!matches(i, argv[1])) continue;
        SDL_GameController *pad = SDL_GameControllerOpen(i);
        if (pad) pads[n++] = pad;
    }
    if (!n) { fprintf(stderr, "Missing SDL controller: %s\n", SDL_GetError()); return 3; }
    // A physical and a virtual DS4 can share the vendor, product and revision.
    // Require the full motion, button and release sequence on the same pad.
    int active = -1, player = 0, passed = 0;
    for (int frame = 0; frame < 200; frame++) {
        SDL_GameControllerUpdate();
        for (int i = 0; i < n; i++) {
            if (active >= 0 && active != i) continue;
            int x = SDL_GameControllerGetAxis(pads[i], SDL_CONTROLLER_AXIS_LEFTX);
            int pressed = SDL_GameControllerGetButton(pads[i], SDL_CONTROLLER_BUTTON_A);
            if (x > 25000 && pressed) {
                active = i;
                player++;
            }
            if (active == i && player >= 3 && abs(x) < 500 && !pressed) passed = 1;
        }
        if (passed) break;
        SDL_Delay(10);
    }
    printf("SDL %s, steps %d, gate %d\n",
           active < 0 ? "no response" : SDL_GameControllerName(pads[active]), player, passed);
    for (int i = 0; i < n; i++) SDL_GameControllerClose(pads[i]);
    SDL_Quit();
    return passed ? 0 : 4;
}
