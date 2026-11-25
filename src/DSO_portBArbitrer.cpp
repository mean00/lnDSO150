/**
 The portB is used at the same time by the LCD and by the key inputs
 The arbitrer is here to make sure they do not conflict by locking and configuring
 the portB exclusively between the 2 use cases

 The default is LCD, input is preempting it
 Care must be taken to drop the LCD from time to time (~ 10 ms) so we dont miss
 key input


 */
#include "DSO_portBArbitrer.h"

#ifdef LN_ENABLE_RUST
extern "C"
{
    void rs_port_arbiter_init(int32_t port, void *tex);
    void rs_port_arbiter_set_input_direction(uint32_t v, uint32_t v2);
    void rs_port_arbiter_set_input_value(uint32_t v);
    void rs_port_arbiter_begin_input();
    void rs_port_arbiter_end_input();
    void rs_port_arbiter_begin_lcd();
    void rs_port_arbiter_end_lcd();
}

DSO_portArbitrer::DSO_portArbitrer(int port, lnMutex *tex)
{
    rs_port_arbiter_init(port, tex);
}
void DSO_portArbitrer::setInputDirectionValue(uint32_t v, uint32_t v2)
{
    rs_port_arbiter_set_input_direction(v, v2);
}
void DSO_portArbitrer::setInputValue(uint32_t v)
{
    rs_port_arbiter_set_input_value(v);
}
void DSO_portArbitrer::beginInput()
{
    rs_port_arbiter_begin_input();
}
void DSO_portArbitrer::endInput()
{
    rs_port_arbiter_end_input();
}
extern bool lcdHasArbiter;
void DSO_portArbitrer::beginLCD()
{
    rs_port_arbiter_begin_lcd();
}
void DSO_portArbitrer::endLCD()
{
    rs_port_arbiter_end_lcd();
}
#else
/**
 */
DSO_portArbitrer::DSO_portArbitrer(int port, lnMutex *tex)
{
    _directionPort = lnGetGpioDirectionRegister(port);
    _valuePort = lnGetGpioValueRegister(port);
    _tex = tex;
    _maxLockOut = 0;
}
/**
 */
void DSO_portArbitrer::setInputDirectionValue(uint32_t v, uint32_t v2)
{
    _inputDirection = v;
    _inputDirection2 = v2;
}
/**
 *
 * @param v
 */
void DSO_portArbitrer::setInputValue(uint32_t v)
{
    _intputValue = v;
}

#define WAIT_A_BIT                                                                                                     \
    asm("nop");                                                                                                        \
    asm("nop");                                                                                                        \
    asm("nop");
/**
 */
void DSO_portArbitrer::beginInput()
{
#ifdef LN_ENABLE_RUST
    rs_port_arbiter_lock();
#else
    _tex->lock();
#endif
    WAIT_A_BIT
    _oldDirection = _directionPort[0];
    _oldDirection2 = _directionPort[1];
    _oldInput = *_valuePort;
    _directionPort[0] = _inputDirection;
    _directionPort[1] = _inputDirection2;
    *_valuePort = _intputValue;
    WAIT_A_BIT
}
/**
 */
void DSO_portArbitrer::endInput()
{
    _directionPort[0] = _oldDirection;
    _directionPort[1] = _oldDirection2;
    *_valuePort = _oldInput;
    WAIT_A_BIT
#ifdef LN_ENABLE_RUST
    rs_port_arbiter_unlock();
#else
    _tex->unlock();
#endif
}
#if 1
extern
#endif
    bool lcdHasArbiter;
/**
 */
void DSO_portArbitrer::beginLCD()
{
#ifdef LN_ENABLE_RUST
    rs_port_arbiter_begin_lcd();
    lcdHasArbiter = true;
#else
    _tex->lock();
    lcdHasArbiter = true;
    _oldTime = lnGetUs();
#endif
}
/**
 */
void DSO_portArbitrer::endLCD()
{
#ifdef LN_ENABLE_RUST
    lcdHasArbiter = false;
    rs_port_arbiter_end_lcd();
#else
    uint32_t nw = lnGetUs();
    lcdHasArbiter = false;
    _tex->unlock();
    nw -= _oldTime;
    if (nw < 50000)
    {
        if (nw > _maxLockOut)
            _maxLockOut = nw;
    }
#endif
}
#endif // LN_ENABLE_RUST
// EOF
