#include "esprit.h"
extern "C"
{
    void rs_main_loop_run();
}

void setup()
{
    Logger("Setuping up DSO...\n");
    rs_main_loop_run();
}

/**
 *
 */
void loop()
{
    Logger("Starting DSO...\n");
    rs_main_loop_run();
}

//
