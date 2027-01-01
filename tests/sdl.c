// A separate SDL2 game loop. Drive the player across a gate and return to rest.
#include <SDL2/SDL.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
int main(int argc, char **argv) {
    if (argc != 2 || SDL_Init(SDL_INIT_GAMECONTROLLER)) return 2;
    SDL_GameController *pad = NULL;
    for (int i=0; i<SDL_NumJoysticks(); i++) {
        if (SDL_JoystickPathForIndex(i) && !strcmp(SDL_JoystickPathForIndex(i),argv[1])) {
            pad=SDL_GameControllerOpen(i);
            if (pad) break;
        }
    }
    if (!pad) { fprintf(stderr,"Missing virtual SDL controller: %s\n",SDL_GetError()); return 3; }
    int player=0, hit=0;
    for(int frame=0; frame<200; frame++) {
        SDL_GameControllerUpdate();
        int x=SDL_GameControllerGetAxis(pad,SDL_CONTROLLER_AXIS_LEFTX);
        if (x>25000) player++;
        if (player>=3 && SDL_GameControllerGetButton(pad,SDL_CONTROLLER_BUTTON_A)) hit=1;
        if (hit && abs(x)<500 && !SDL_GameControllerGetButton(pad,SDL_CONTROLLER_BUTTON_A)) break;
        SDL_Delay(10);
        if(frame==199) hit=0;
    }
    printf("SDL %s, steps %d, gate %d\n",SDL_GameControllerName(pad),player,hit);
    SDL_GameControllerClose(pad);
    SDL_Quit();
    return hit?0:4;
}
