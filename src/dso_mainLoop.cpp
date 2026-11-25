#include "nvmCore.h"
//
#include "dso_calibrate.h"
#include "dso_capture.h"
#include "dso_control.h"
#include "dso_display.h"
#include "dso_events.h"
#include "dso_gfx.h"
#include "dso_menuEngine.h"
#include "dso_show_capture.h"
#include "dso_uiFunctions.h"
#ifdef DSO_ENABLE_USB
#include "dso_usbd_api.h"
#endif
//--
lnFastEventGroup *evtGroup;
extern DSOControl *control;

//--
float *captureBuffer;
uint8_t *displayData;

#ifdef LN_ENABLE_RUST
extern "C"
{
    void rs_redraw_everything();
    void rs_control_cb(int evt);
    void rs_capture_cb();
    [[noreturn]] void rs_main_loop_run();
}

void ControlCb(DSOControl::DSOEvent evt)
{
    rs_control_cb(static_cast<int>(evt));
}

void CaptureCb()
{
    rs_capture_cb();
}

void redrawEverything()
{
    rs_redraw_everything();
}
#else
/**
 *
 * @param evt
 */
void ControlCb(DSOControl::DSOEvent evt)
{
    switch (evt)
    {
    case DSOControl::DSOEventCoupling:
        evtGroup->setEvents(DSO_EVT_COUPLING);
        break;

    case DSOControl::DSOEventControl:
        evtGroup->setEvents(DSO_EVT_UI);
        break;
    default:
        xAssert(0);
        break;
    }
}

/**
 *
 * @param evt
 */
void CaptureCb()
{
    evtGroup->setEvents(DSO_EVT_CAPTURE);
}
/**
 *
 */
void redrawEverything()
{
    DSODisplay::cleanup();
    DSO_GFX::setSmallFont();
    DSODisplay::drawGrid();
    DSODisplay::drawStatsBackGround();
    DSODisplay::drawCoupling(control->geCouplingStateAsText(), false);
    DSODisplay::drawTrigger(DSOCapture::getTriggerModeAsText(), false);
}
#endif

/**
 *
 */
extern lnNvm *nvm;
void mainLoop()
{
    captureBuffer = new float[240];
    displayData = new uint8_t[240];

    DSOCapture::setVoltageRange(DSOCapture::DSO_VOLTAGE_1V);
    DSOCapture::setTimeBase(DSOCapture::DSO_TIME_BASE_1MS);

    DSOInputGain::preComputeMultiplier();
    control->loadSettings();

    evtGroup = new lnFastEventGroup;
    evtGroup->takeOwnership();
    control->changeCb(ControlCb);

    Logger("Loading calibration data\n");
    if (!DSOCalibrate::loadCalibrationData())
    {
        nvm->format();
        DSOCalibrate::zeroCalibrate();
    }
    DSOInputGain::postComputeMultiplier();

    DSOCapture::setCouplingMode(control->getCouplingState() == DSOControl::DSO_COUPLING_AC);
    DSOCapture::setTriggerMode(DSOCapture::Trigger_Rising);
    DSOCapture::setTriggerMode(DSOCapture::Trigger_Run);
    DSOCapture::setTriggerVoltage(1.0);

    redrawEverything();
    ui::initUiEvent();
    DSOCapture::setCb(CaptureCb);
    DSOCapture::startCapture(240);

    // Start USB
#ifdef DSO_ENABLE_USB
    usbd::init();
#endif

    // and go!
#ifdef LN_ENABLE_RUST
    rs_main_loop_run();
#else
    int loop = 0;
    while (1)
    {
        xDelay(1); // if we go too fast , it will be stuck (?)
        int evt = evtGroup->waitEvents(0xff, 100);
        if (!evt)
        {
            show::showTriggerState();
            loop &= 0xff;
            if (!loop)
                Logger("*\n");
            continue;
        }

        if (evt & DSO_EVT_UI)
        {
            ui::processUiEvent();
        }
#ifdef DSO_ENABLE_USB
        if (evt & DSO_EVT_USB)
        {
            usbd::processUsbEvent();
        }
#endif
        if (evt & DSO_EVT_CAPTURE)
        {
            show::showCapture();
        }
        if (evt & DSO_EVT_COUPLING)
        {
            DSODisplay::drawCoupling(control->geCouplingStateAsText(), false);
            DSOCapture::setCouplingMode(control->getCouplingState() == DSOControl::DSO_COUPLING_AC);
        }
        show::showTriggerState();
    }
#endif
}
// EOF
