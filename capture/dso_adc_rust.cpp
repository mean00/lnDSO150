#include "dso_adc.h"

extern "C"
{
    void *rs_dso_adc_create(int instance, int timer, int channel);
    void rs_dso_adc_destroy(void *ptr);
    bool rs_dso_adc_set_callbacks(void *ptr, const void *cb);
    void rs_dso_adc_set_cb(void *ptr, adcCb *cb);
    bool rs_dso_adc_set_source(void *ptr, int fq, uint32_t pin, int divider, int cycles, int oversampling_log2);
    bool rs_dso_adc_start_dma_transfer(void *ptr, int n, uint16_t *output);
    bool rs_dso_adc_start_triggered_dma(void *ptr, int n, uint16_t *output);
    void rs_dso_adc_stop_capture(void *ptr);
}

static void *s_rs_adc = nullptr;

void lnBaseAdc::setup()
{
}

lnDSOAdc::lnDSOAdc(int instance, int timer, int channel)
    : lnBaseAdc(instance), _state(IDLE), _timer(timer), _channel(channel), _fq(0), _adcTimer(nullptr),
      _captureCb(nullptr), _pin(NoPin), _nbSamples(0), _output(nullptr), _triggerLocation(0), _cb(nullptr)
{
    s_rs_adc = rs_dso_adc_create(instance, timer, channel);
}

lnDSOAdc::~lnDSOAdc()
{
    if (s_rs_adc)
    {
        rs_dso_adc_destroy(s_rs_adc);
        s_rs_adc = nullptr;
    }
}

bool lnDSOAdc::setSource(int fq, lnPin pin, lnADC_DIVIDER divider, lnADC_CYCLES cycles, int overSamplingLog2)
{
    _fq = fq;
    _pin = pin;
    return rs_dso_adc_set_source(s_rs_adc, fq, (uint32_t)pin, (int)divider, (int)cycles, overSamplingLog2);
}

bool lnDSOAdc::startDmaTransfer(int n, uint16_t *output)
{
    return rs_dso_adc_start_dma_transfer(s_rs_adc, n, output);
}

bool lnDSOAdc::startTriggeredDma(int n, uint16_t *output)
{
    return rs_dso_adc_start_triggered_dma(s_rs_adc, n, output);
}

void lnDSOAdc::stopCapture()
{
    rs_dso_adc_stop_capture(s_rs_adc);
}

void lnDSOAdc::endCapture()
{
}

bool lnDSOAdc::setCallbacks(const lnDSOADCCallbacks *cb)
{
    _cb = cb;
    return rs_dso_adc_set_callbacks(s_rs_adc, cb);
}

void lnDSOAdc::setCb(adcCb *c)
{
    _captureCb = c;
    rs_dso_adc_set_cb(s_rs_adc, c);
}
