
#include "dso_captureState.h"

#ifdef LN_ENABLE_RUST
extern "C"
{
    void rs_capture_state_start();
    void rs_capture_state_stop();
    void rs_capture_state_toggle();
    void rs_capture_state_processed();
    void rs_capture_state_user_press();
    uint8_t rs_capture_state_get_arming_mode();
    void rs_capture_state_set_arming_mode(uint8_t mode);
}

void DSOCaptureState::toggleState()
{
    rs_capture_state_toggle();
}
void DSOCaptureState::stopCapture()
{
    rs_capture_state_stop();
}
void DSOCaptureState::startCapture()
{
    rs_capture_state_start();
}
void DSOCaptureState::captureProcessed()
{
    rs_capture_state_processed();
}
DSO_ArmingMode DSOCaptureState::getArmingMode()
{
    return static_cast<DSO_ArmingMode>(rs_capture_state_get_arming_mode());
}
void DSOCaptureState::setArmingMode(DSO_ArmingMode mode)
{
    rs_capture_state_set_arming_mode(static_cast<uint8_t>(mode));
}
void DSOCaptureState::userPress()
{
    rs_capture_state_user_press();
}
#else

static DSO_ArmingMode armingMode = DSO_CAPTURE_MULTI;
static bool captureStateCapturing = true;

/**
 *
 */
void DSOCaptureState::toggleState()
{
    if (captureStateCapturing)
        stopCapture();
    else
        startCapture();
}
/**
 *
 *
 */
void DSOCaptureState::stopCapture()
{
    captureStateCapturing = false;
    switch (DSOCapture::state())
    {
    case DSOCapture::CAPTURE_RUNNING:
    case DSOCapture::CAPTURE_DONE:
        DSOCapture::stopCapture();
        break;
    default:
        break;
    }
}

/**
 *
 */
void DSOCaptureState::startCapture()
{
    captureStateCapturing = true;
    switch (DSOCapture::state())
    {
    case DSOCapture::CAPTURE_STOPPED:
        DSOCapture::startCapture(240);
        break;
    default:
        break;
    }
}
/**
 *
 */
void DSOCaptureState::captureProcessed()
{
    switch (armingMode)
    {
    case DSO_CAPTURE_MULTI:
        DSOCapture::startCapture(240);
        break;
    case DSO_CAPTURE_SINGLE:
        DSOCapture::stopCapture();
        break;
    default:
        xAssert(0);
        break;
    }
}
/**
 */
DSO_ArmingMode DSOCaptureState::getArmingMode()
{
    return armingMode;
}
/**
 */
void DSOCaptureState::setArmingMode(DSO_ArmingMode mode)
{
    armingMode = mode;
}
/**
 *
 */
void DSOCaptureState::userPress()
{
    switch (armingMode)
    {
    case DSO_CAPTURE_MULTI:
        toggleState();
        break;
    case DSO_CAPTURE_SINGLE:
        startCapture();
        break;
    default:
        xAssert(0);
        break;
    }
}
#endif
// -- EOF --