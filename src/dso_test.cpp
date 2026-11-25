#include "DSO_portBArbitrer.h"
#include "dso_adc_gain.h"
#include "dso_calibrate.h"
#include "dso_capture.h"
#include "dso_control.h"
#include "dso_display.h"
#include "dso_gfx.h"
#include "dso_menuEngine.h"
#include "dso_test_signal.h"
#include "esprit.h"
#include "gd32/nvm_gd32.h"
#include "ili_ln8bits.h"
#include "lnCpuID.h"
#include "lnStopWatch.h"
#include "pinConfiguration.h"

#ifdef LN_ENABLE_RUST
extern "C" void rs_test_func();
void testFunc()
{
    rs_test_func();
}
#else
void testFunc()
{
    DSODisplay::clearScreen();
    DSODisplay::printString(8, 64, "abcdefghijklmnop rstuvwxyz0123456789");

    //        while(1)
    {
    }
}
#endif
