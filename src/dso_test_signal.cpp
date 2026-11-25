/***************************************************
  DSO-stm32duino test signal driver
 * (c) mean 2019 fixounet@free.fr
 ****************************************************/

#include "dso_test_signal.h"
#include "lnTimer.h"

#ifdef LN_ENABLE_RUST
extern "C"
{
    void rs_test_signal_init(uint32_t pin_signal, uint32_t pin_amp);
    bool rs_test_signal_set_frequency(int fq);
    int rs_test_signal_get_frequency();
    bool rs_test_signal_set_amplitude(uint32_t pin_amp, bool large);
    bool rs_test_signal_get_amplitude();
}

DSO_testSignal::DSO_testSignal(lnPin pin, lnPin pinAmp)
{
    this->pinAmp = pinAmp;
    this->pinSignal = pin;
    _timer = nullptr;
    _fq = 1000;
    _large = true;
    rs_test_signal_init(static_cast<uint32_t>(pin), static_cast<uint32_t>(pinAmp));
}

bool DSO_testSignal::setFrequency(int fq)
{
    _fq = fq;
    return rs_test_signal_set_frequency(fq);
}

int DSO_testSignal::getFrequency(void)
{
    return rs_test_signal_get_frequency();
}

bool DSO_testSignal::setAmplitude(bool large)
{
    _large = large;
    return rs_test_signal_set_amplitude(static_cast<uint32_t>(pinAmp), large);
}

bool DSO_testSignal::getAmplitude()
{
    return rs_test_signal_get_amplitude();
}
#else

/**
 */

DSO_testSignal::DSO_testSignal(lnPin pin, lnPin pinAmp)
{
    this->pinAmp = pinAmp;
    this->pinSignal = pin;
    setAmplitude(true);
    lnPinMode(pinSignal, lnPWM);
    _timer = new lnTimer(pinSignal);
    _timer->setPwmMode(50);
    _timer->enable();
    _fq = 1000;
    _large = true;
    setFrequency(_fq);
}
/**
 */
bool DSO_testSignal::setFrequency(int fq)
{
    _fq = fq;
    _timer->disable();
    _timer->setPwmFrequency(fq);
    _timer->enable();
    return true;
}
/**
 *
 * @param fq
 * @return
 */
int DSO_testSignal::getFrequency(void)
{
    return _fq;
}
/**
 * The actual output is connected like that
 *    PA7  --- R16
 *    PA12 --- R31 Ohm----> out
 *
 *     So if PA12 is floating, out is the PA7 output @3.3v
 *     if PA12 is output to the ground, output is 3.3*R31/(R16+R31)= ~ 100 mv
 *
 *
 */
bool DSO_testSignal::setAmplitude(bool large)
{
    _large = large;
#ifndef USE_FNIRSI_BUTTON
    if (large)
    {
        lnPinMode(pinAmp, lnINPUT_FLOATING);
    }
    else
    {
        lnPinMode(pinAmp, lnOUTPUT_OPEN_DRAIN);
        lnDigitalWrite(pinAmp, 0);
    }
#endif
    return true;
}
/**
 *
 * @return
 */
bool DSO_testSignal::getAmplitude()
{
    return _large;
}
#endif
// EOF
